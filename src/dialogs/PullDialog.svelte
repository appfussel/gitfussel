<script lang="ts">
  import { onMount } from "svelte";
  import Modal from "../components/Modal.svelte";
  import { api, type Branch, type Remote } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { useFlows } from "../lib/flows";
  import { useRepo } from "../lib/repo.svelte";

  let { onClose }: { onClose: () => void } = $props();

  const repo = useRepo();
  const { id } = repo;
  const { notify } = app;
  const flows = useFlows();
  const initial = () => repo.info;
  let remotes = $state<Remote[]>([]);
  let branches = $state<Branch[]>([]);
  let remote = $state(initial()?.upstreamTracking?.remote ?? "");
  let branch = $state(initial()?.upstreamTracking?.branch ?? initial()?.head ?? "");
  let rebase = $state(false);

  onMount(() => {
    api.remotes(id).then((r) => {
      remotes = r;
      remote = remote || r[0]?.name || "";
    });
    api.branches(id).then((b) => (branches = b));
  });

  const remoteBranches = $derived(branches.filter((b) => b.remote && b.name.startsWith(`${remote}/`)).map((b) => b.name.slice(remote.length + 1)));

  const pull = async () => {
    onClose();
    const ok = await flows.operate(`Pull ${remote}/${branch}`, () => api.pull(id, remote, branch, rebase).then(() => true));
    if (ok) notify("success", `Pulled ${remote}/${branch}`);
  };
</script>

<Modal title={`Pull into ${repo.info?.head ?? "HEAD"}`} {onClose}>
  <div class="form">
    <label>
      <span>Remote</span>
      <select bind:value={remote}>
        {#each remotes as r (r.name)}
          <option value={r.name}>{r.name}</option>
        {/each}
      </select>
    </label>
    <label>
      <span>Branch</span>
      <input list="pull-branches" bind:value={branch} />
      <datalist id="pull-branches">
        {#each remoteBranches as b (b)}
          <option value={b}></option>
        {/each}
      </datalist>
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={rebase} />
      Rebase instead of merge
    </label>
  </div>
  {#snippet footer()}
    <button onclick={onClose}>Cancel</button>
    <button class="primary" disabled={!remote || !branch} onclick={pull}>Pull</button>
  {/snippet}
</Modal>
