<script lang="ts">
  import Modal from "uifussel/components/Modal.svelte";
  import CompareCommits from "./CompareCommits.svelte";
  import CompareFiles from "./CompareFiles.svelte";
  import { api, errorMessage, logQuery, type ChangedFile, type Commit } from "../lib/api";
  import { useRepo } from "../lib/repo.svelte";

  type Tab = "theirs" | "ours" | "files";

  /** Compare with Current: commits on either side only, and the files that differ. */
  let { branch, onClose }: { branch: string; onClose: () => void } = $props();

  const repo = useRepo();
  const current = $derived(repo.info?.head ?? "HEAD");
  let tab = $state<Tab>("theirs");
  let theirs = $state.raw<Commit[] | null>(null);
  let ours = $state.raw<Commit[] | null>(null);
  let files = $state.raw<ChangedFile[] | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    const id = repo.id;
    const head = current;
    const other = branch;
    const range = (from: string, to: string) => api.log(id, { ...logQuery({ limit: 1000 }), range: `${from}..${to}` });
    Promise.all([range(head, other), range(other, head), api.diffRevisions(id, head, other)]).then(
      ([t, o, f]) => {
        theirs = t;
        ours = o;
        files = f;
      },
      (e) => (error = errorMessage(e)),
    );
  });

  const count = (list: unknown[] | null) => (list ? ` (${list.length})` : "");
</script>

<Modal title={`Comparing ${current} with ${branch}`} wide="full" {onClose}>
  <div class="compare">
    <nav class="tabs compare-tabs">
      <button class={tab === "theirs" ? "tab active" : "tab"} onclick={() => (tab = "theirs")}>
        Commits in {branch} not in {current}{count(theirs)}
      </button>
      <button class={tab === "ours" ? "tab active" : "tab"} onclick={() => (tab = "ours")}>
        Commits in {current} not in {branch}{count(ours)}
      </button>
      <button class={tab === "files" ? "tab active" : "tab"} onclick={() => (tab = "files")}>
        Files{count(files)}
      </button>
    </nav>
    {#if error}
      <p class="error-text">{error}</p>
    {:else if tab === "files"}
      <CompareFiles {files} from={current} to={branch} />
    {:else}
      {#key tab}
        <CompareCommits commits={tab === "theirs" ? theirs : ours} />
      {/key}
    {/if}
  </div>
</Modal>
