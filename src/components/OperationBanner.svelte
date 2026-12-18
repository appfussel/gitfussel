<script lang="ts">
  import ConflictsDialog from "../dialogs/ConflictsDialog.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import { api, shortId } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { BadIcon, BisectIcon, GoodIcon, LogIcon, SkipIcon } from "../lib/icons";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { useFlows } from "../lib/flows";
  import { describeCommit, useOperation } from "../lib/operation.svelte";
  import { useRepo } from "../lib/repo.svelte";

  let { onShowLog }: { onShowLog: (commit: string) => void } = $props();

  const repo = useRepo();
  const { id } = repo;
  const { show, confirm } = dialogs;
  const { notify } = app;
  const flows = useFlows();
  const running = useOperation();
  const operation = $derived(repo.info?.operation);
  const conflicts = $derived(repo.status.filter((s) => s.unstaged === "conflicted").length);

  let dialogOpen = false;
  const openConflicts = () => {
    if (dialogOpen) return;
    dialogOpen = true;
    show(ConflictsDialog, (close) => ({ onClose: () => close() })).finally(() => (dialogOpen = false));
  };

  // A merge, rebase or pick that stops on conflicts opens the conflicts dialog right away.
  let seen = -1;
  $effect(() => {
    if (seen === 0 && conflicts > 0) openConflicts();
    seen = conflicts;
  });

  const canSkip = $derived(operation === "rebase" || operation === "cherry-pick" || operation === "revert");
  const abort = async () => {
    const op = operation;
    if (!(await confirm(`Abort ${op}`, `Abort the ${op} and go back to the state before it started?`, "Abort", true))) return;
    await flows.operate(`Abort ${op}`, () => api.abortOperation(id));
    // Still rebasing: Git will not overwrite what an interrupted step left in the working tree.
    if (op !== "rebase" || (await api.branchInfo(id).catch(() => null))?.operation !== "rebase") return;
    const forced = await confirm(
      "The rebase cannot be aborted",
      "Git refuses because files of an interrupted step are in the way. Force the abort? It leaves the rebase and checks out the branch as it was before the rebase started, overwriting those files.",
      "Force Abort",
      true,
    );
    if (forced && (await flows.operate("Force abort rebase", () => api.forceAbortRebase(id).then(() => true))) === true) {
      notify("success", "Left the rebase and checked out the branch as it was before");
    }
  };
  const step = $derived(describeCommit(running.current));

  const bisect = $derived(repo.bisect);
  /** The commit the bisect is about: the first bad one once found, else the one to test. */
  const tested = $derived(bisect?.firstBad ?? repo.info?.headCommit ?? null);
  let testedSummary = $state("");
  $effect(() => {
    const commit = operation === "bisect" ? tested : null;
    testedSummary = "";
    if (commit) api.logDetails(id, commit).then((d) => tested === commit && (testedSummary = d.message.split("\n")[0]), () => {});
  });
  const ready = $derived(!!bisect?.bad && !!bisect.good.length);
</script>

{#if operation === "bisect"}
  <div class="banner bisect-banner">
    <Icon of={BisectIcon} />
    <span class="ellipsis banner-text">
      {#if bisect?.firstBad}
        <strong>First bad commit:</strong>
        <span class="entry-ref">{shortId(bisect.firstBad)}</span>
        {testedSummary}
      {:else if !ready}
        <strong>Bisecting</strong>
        <span class="muted"> · {bisect?.bad ? "Mark a good commit" : "Mark a bad commit"}, here for the checked-out one or in the log</span>
      {:else}
        <strong>Bisecting</strong> · testing <span class="entry-ref">{shortId(tested)}</span>
        {testedSummary}
        <span class="muted"> · {bisect?.remaining} commits left{bisect?.steps ? `, about ${bisect.steps} more step${bisect.steps === 1 ? "" : "s"}` : ""}</span>
      {/if}
    </span>
    <span class="spacer"></span>
    {#if bisect?.firstBad}
      <button class="with-icon" onclick={() => bisect?.firstBad && onShowLog(bisect.firstBad)}><Icon of={LogIcon} />Show in Log</button>
    {:else}
      <button class="with-icon" title="The checked-out commit does not have the problem" onclick={() => flows.bisectMark("good")}><Icon of={GoodIcon} />Good</button>
      <button class="with-icon" title="The checked-out commit has the problem" onclick={() => flows.bisectMark("bad")}><Icon of={BadIcon} />Bad</button>
      {#if ready}<button class="with-icon" title="The checked-out commit cannot be tested" onclick={() => flows.bisectMark("skip")}><Icon of={SkipIcon} />Skip</button>{/if}
    {/if}
    <button class={bisect?.firstBad ? "primary" : "danger"} title={bisect?.original ? `Check out ${bisect.original} again` : undefined} onclick={flows.bisectReset}>End bisect</button>
  </div>
{:else if operation || conflicts > 0}
  <div class="banner">
    <span class="ellipsis banner-text">
      {#if operation}<strong>{running.current?.title ?? `${operation} in progress`}</strong>{:else}<strong>Unresolved conflicts</strong>{/if}
      {#if step}<span class="muted"> · {step}</span>{/if}
      {#if conflicts > 0}<span class="banner-conflicts">{` · ${conflicts} conflicted file${conflicts === 1 ? "" : "s"}`}</span>{/if}
    </span>
    <span class="spacer"></span>
    {#if conflicts > 0}
      <button class="primary" onclick={openConflicts}>Resolve…</button>
    {/if}
    {#if operation}
      <button disabled={conflicts > 0} onclick={() => flows.operate(`Continue ${operation}`, () => api.continueOperation(id))}>Continue</button>
      {#if canSkip}<button onclick={() => flows.operate("Skip commit", () => api.skipOperation(id))}>Skip</button>{/if}
      <button class="danger" onclick={abort}>Abort</button>
    {/if}
  </div>
{/if}
