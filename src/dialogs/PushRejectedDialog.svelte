<script lang="ts" module>
  import type { ErrorData } from "../lib/api";

  export type PushRejection = Extract<ErrorData, { type: "pushRejected" }>;

  /** What to do after a rejected push: force it over the remote commits, update first, or leave it. */
  export type RejectedChoice = "force" | "update" | null;
</script>

<script lang="ts">
  import Modal from "uifussel/components/Modal.svelte";
  import { api, formatTime, logQuery, type Commit } from "../lib/api";
  import { useRepo } from "../lib/repo.svelte";

  /** The rejected-push dialog, as IDEA asks after a push the remote refused. */
  let {
    rejection,
    forbidden,
    onClose,
  }: {
    rejection: PushRejection;
    /** Why force pushing is not allowed here (a protected branch), if it is not. */
    forbidden?: string;
    onClose: (choice: RejectedChoice) => void;
  } = $props();

  const divergence = $derived(rejection.divergence);
  const source = $derived(rejection.source);
  const upstream = $derived(rejection.upstream);
  let commits = $state<Commit[] | null>(null);
  const { id } = useRepo();

  $effect(() => {
    if (!divergence) return;
    api.log(id, logQuery({ range: `${divergence.localTip}..${divergence.remoteTip}`, limit: 20 })).then((c) => (commits = c), () => (commits = []));
  });

  const count = $derived(divergence?.remoteCommits ?? 0);
</script>

<Modal title="Push Rejected" onClose={() => onClose(null)} wide>
  <div class="push-rejected">
    <p>
      Pushing <strong>{source}</strong> to <strong>{upstream}</strong> was rejected: the remote has changes that {source} does not have.
    </p>
    {#if divergence}
      <p>
        {upstream} has {count} commit{count === 1 ? "" : "s"} that {count === 1 ? "is" : "are"} not in {source}. After a rebase, amend or
        squash that is expected: force push with lease replaces them, and fails if someone pushed in the meantime. If somebody else
        pushed them, update first instead.
      </p>
      <h3>Replaced by a force push</h3>
      <ul class="list commit-preview">
        {#each commits ?? [] as c (c.id)}
          <li>
            <code>{c.shortId}</code> {c.summary}
            <span class="spacer"></span>
            <span class="muted small-text">{c.author}, {formatTime(c.timeMs)}</span>
          </li>
        {/each}
        {#if commits !== null && count > commits.length}<li class="muted">… and {count - commits.length} more</li>{/if}
      </ul>
      {#if forbidden}<p class="error-text">{forbidden}</p>{/if}
    {:else}
      <p>The remote has commits that were not fetched yet. Update the branch first, then push again.</p>
    {/if}
  </div>
  {#snippet footer()}
    <button onclick={() => onClose(null)}>Cancel</button>
    <span class="spacer"></span>
    <button class={divergence ? undefined : "primary"} onclick={() => onClose("update")}>Update…</button>
    {#if divergence}
      <button class="danger" disabled={!!forbidden} title={forbidden} onclick={() => onClose("force")}>Force Push</button>
    {/if}
  {/snippet}
</Modal>
