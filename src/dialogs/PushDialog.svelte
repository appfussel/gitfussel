<script lang="ts">
  import { onMount } from "svelte";
  import Modal from "../components/Modal.svelte";
  import PullDialog from "./PullDialog.svelte";
  import PushRejectedDialog, { type PushRejection, type RejectedChoice } from "./PushRejectedDialog.svelte";
  import { api, formatTime, logQuery, type Branch, type Commit, type IdeError, type Remote } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { dialogs } from "../lib/dialogs.svelte";
  import { useFlows } from "../lib/flows";
  import { useRepo } from "../lib/repo.svelte";

  let { onClose }: { onClose: () => void } = $props();

  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const { isProtected } = useFlows();
  const { show } = dialogs;
  const head = $derived(repo.info?.head ?? "");
  const initial = () => repo.info;
  let remotes = $state<Remote[]>([]);
  let branches = $state<Branch[]>([]);
  let remote = $state(initial()?.upstreamTracking?.remote ?? "");
  let target = $state(initial()?.upstreamTracking?.branch ?? initial()?.head ?? "");
  let force = $state(false);
  let setUpstream = $state(!initial()?.upstream);
  let commits = $state<Commit[]>([]);
  let noVerify = $state(false);
  let incoming = $state(0);

  onMount(() => {
    api.remotes(id).then((r) => {
      remotes = r;
      remote = remote || r[0]?.name || "";
    });
    api.branches(id).then((b) => (branches = b));
  });

  const remoteRef = $derived(`${remote}/${target}`);
  const exists = $derived(branches.some((b) => b.remote && b.name === remoteRef));

  $effect(() => {
    if (!remote || !target) return;
    const query = exists ? logQuery({ range: `${remoteRef}..HEAD`, limit: 200 }) : logQuery({ branch: "HEAD", limit: 50 });
    api.log(id, query).then((c) => (commits = c), () => (commits = []));
    // Commits on the remote branch that HEAD lacks: after a rebase the old ones are still there.
    if (exists) api.log(id, logQuery({ range: `HEAD..${remoteRef}`, limit: 1000 })).then((c) => (incoming = c.length), () => (incoming = 0));
    else incoming = 0;
  });

  const protectedTarget = $derived(isProtected(target));

  const diverged = $derived(exists && incoming > 0 && commits.length > 0);

  const push = async () => {
    onClose();
    const caught: { rejection?: PushRejection } = {};
    const report = await run(
      `Push ${head} to ${remoteRef}`,
      () => api.push(id, { branch: head, remote, target, forceWithLease: force && !protectedTarget, setUpstream, noVerify }),
      {
        quiet: (e) => {
          const data = (e as IdeError | null)?.data;
          if (data?.type !== "pushRejected") return false;
          caught.rejection = data;
          return true;
        },
      },
    );
    refresh();
    if (caught.rejection) return rejected(caught.rejection);
    if (report) {
      const upToDate = report.refs.length > 0 && report.refs.every((r) => r.status === "upToDate");
      notify("success", upToDate ? "Everything up to date" : `${force && !protectedTarget ? "Force pushed" : "Pushed"} ${head} to ${remoteRef}`);
    }
  };

  // The remote refused the push: offer to force it, leased on the remote tip just seen, or to update.
  const rejected = async (rejection: PushRejection) => {
    const targetName = rejection.divergence?.target ?? rejection.upstream.replace(/^[^/]+\//, "");
    const forbidden = isProtected(targetName) ? `${targetName} is a protected branch: it is never force pushed.` : undefined;
    const choice = await show(PushRejectedDialog, (close: (choice: RejectedChoice) => void) => ({ rejection, forbidden, onClose: close }));
    if (choice === "update") {
      show(PullDialog, (close) => ({ onClose: () => close() }));
    } else if (choice === "force" && rejection.divergence && !forbidden) {
      const divergence = rejection.divergence;
      const report = await run(`Force push ${divergence.source} to ${rejection.upstream}`, () => api.forcePushRejected(id, divergence, noVerify));
      refresh();
      if (report) notify("success", `Force pushed ${divergence.source} to ${rejection.upstream}`);
    }
  };
</script>

<Modal title={`Push ${head}`} {onClose} wide>
  <div class="push-dialog">
    <div class="row">
      <span>{head} →</span>
      <select bind:value={remote}>
        {#each remotes as r (r.name)}
          <option value={r.name}>{r.name}</option>
        {/each}
      </select>
      <span>/</span>
      <input bind:value={target} />
      {#if !exists && remote && target}<span class="tag new">new</span>{/if}
    </div>
    <h3>{exists ? `${commits.length} commit(s) to push` : "New branch, latest commits:"}</h3>
    <ul class="list commit-preview">
      {#each commits as c (c.id)}
        <li>
          <code>{c.shortId}</code> {c.summary}
          <span class="spacer"></span>
          <span class="muted small-text">{c.author}, {formatTime(c.timeMs)}</span>
        </li>
      {/each}
      {#if commits.length === 0}<li class="muted">Nothing to push</li>{/if}
    </ul>
    {#if diverged}
      <div class="push-diverged{force ? ' forced' : ''}">
        <span class="push-sync">↑{commits.length} ↓{incoming}</span>
        <span>
          {remoteRef} has {incoming} commit{incoming === 1 ? "" : "s"} that {head} does not have.
          {protectedTarget
            ? `${target} is protected, so update it before pushing.`
            : force
              ? "They will be replaced, unless someone pushed in the meantime."
              : "After a rebase or amend that is expected: push with force with lease. Otherwise update first."}
        </span>
        {#if !protectedTarget && !force}
          <button class="small" onclick={() => (force = true)}>Use Force with Lease</button>
        {/if}
      </div>
    {/if}
    <label class="check">
      <input type="checkbox" bind:checked={setUpstream} />
      Set as upstream
    </label>
    <label class="check" title={protectedTarget ? `${target} is a protected branch` : undefined}>
      <input type="checkbox" bind:checked={force} disabled={protectedTarget} />
      Force with lease{protectedTarget ? " (protected branch)" : ""}
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={noVerify} />
      Skip pre-push hook
    </label>
  </div>
  {#snippet footer()}
    <button onclick={onClose}>Cancel</button>
    <button class={force ? "danger" : "primary"} disabled={!remote || !target} onclick={push}>{force ? "Force push" : "Push"}</button>
  {/snippet}
</Modal>
