<script lang="ts" module>
  import type { MergeVersions } from "../lib/api";

  /** What one side did to a conflicted file. */
  function change(versions: MergeVersions | undefined, side: "ours" | "theirs"): string {
    if (!versions) return "";
    if (versions[side] === null) return "Deleted";
    if (versions.base === null) return "Added";
    return "Modified";
  }

  /** Labels of the user's side and the other side, as the merge editor names them. */
  export function sideLabels(sides: { reversed: boolean; branch: string | null; otherBranch: string | null; commit: string | null } | null | undefined) {
    return {
      yours: sides?.branch ?? "HEAD",
      theirs: sides?.otherBranch ?? sides?.commit ?? "incoming",
    };
  }
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import FileIcon from "../components/FileIcon.svelte";
  import Modal from "uifussel/components/Modal.svelte";
  import MergeDialog from "./MergeDialog.svelte";
  import { api, baseName, dirName } from "../lib/api";
  import { useFlows } from "../lib/flows";
  import { describeCommit, useOperation } from "../lib/operation.svelte";
  import { app } from "../lib/app.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { useRepo } from "../lib/repo.svelte";

  /** The conflicted files of the operation in progress, as IDEA's Conflicts dialog lists them. */
  let { onClose }: { onClose: () => void } = $props();

  const repo = useRepo();
  const { run } = app;
  const flows = useFlows();
  const op = useOperation();
  const opState = $derived(op.current);
  const files = $derived(repo.status.filter((s) => s.unstaged === "conflicted").map((s) => s.relPath));
  let selected = $state<string[]>([]);
  let versions = $state.raw<Record<string, MergeVersions>>({});
  const labels = $derived(sideLabels(opState?.sides));
  const key = $derived(files.join("\n"));

  $effect(() => {
    const id = repo.id;
    void key;
    let alive = true;
    untrack(() => {
      for (const f of files) {
        api.mergeVersions(id, f).then(
          (v) => alive && (versions = { ...versions, [f]: v }),
          () => {},
        );
      }
      const kept = selected.filter((f) => files.includes(f));
      selected = kept.length ? kept : files.slice(0, 1);
    });
    return () => {
      alive = false;
    };
  });

  // Once the last file is resolved, a rebase or pick goes on by itself, like in the IDE.
  let hadFiles = false;
  const operation = $derived(opState?.operation);
  const continues = $derived(operation === "rebase" || operation === "cherry-pick" || operation === "revert");
  const fileCount = $derived(files.length);
  $effect(() => {
    const count = fileCount;
    const goesOn = continues;
    untrack(() => {
      if (count > 0) hadFiles = true;
      else if (hadFiles && goesOn) {
        onClose();
        flows.operate(`Continue ${operation}`, () => api.continueOperation(repo.id));
      }
    });
  });

  const accept = async (side: "ours" | "theirs") => {
    const targets = selected.length ? selected : files;
    const label = side === "ours" ? labels.yours : labels.theirs;
    await run(`Accept ${label} for ${targets.length} file(s)`, () => api.acceptConflictSide(repo.id, targets, side));
    repo.refresh();
  };

  const merge = (path: string) => dialogs.show(MergeDialog, (close) => ({ path, onClose: () => close() })).then(repo.refresh);
  const single = $derived(selected.length === 1 ? selected[0] : null);
  const binary = $derived(single ? versions[single]?.binary : false);

  const click = (f: string, e: MouseEvent) => {
    if (e.ctrlKey || e.metaKey) selected = selected.includes(f) ? selected.filter((x) => x !== f) : [...selected, f];
    else if (e.shiftKey && selected.length) {
      const a = files.indexOf(selected[selected.length - 1]);
      const b = files.indexOf(f);
      selected = files.slice(Math.min(a, b), Math.max(a, b) + 1);
    } else selected = [f];
  };

  const step = $derived(describeCommit(opState));
</script>

<Modal title="Conflicts" {onClose} wide>
  {#snippet footer()}<button onclick={onClose}>Close</button>{/snippet}
  {#if opState}
    <p class="conflicts-context">
      <strong>{opState.title}</strong>
      {#if step}<span class="muted"> · {step}</span>{/if}
    </p>
  {/if}
  {#if files.length === 0}
    <p>{operation === "merge" ? "All conflicts are resolved. Commit the changes to conclude the merge." : "All conflicts are resolved."}</p>
  {:else}
    <div class="conflicts-dialog">
      <table class="conflicts-table">
        <thead>
          <tr>
            <th>Name</th>
            <th title="Your side: Accept Yours keeps it">Yours ({labels.yours})</th>
            <th title="The other side: Accept Theirs keeps it">Theirs ({labels.theirs})</th>
          </tr>
        </thead>
        <tbody>
          {#each files as f (f)}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
            <tr class={selected.includes(f) ? "selected" : undefined} onclick={(e) => click(f, e)} ondblclick={() => !versions[f]?.binary && merge(f)}>
              <td>
                <span class="conflict-file">
                  <FileIcon path={f} />
                  <span class="file-name kind-conflicted">{baseName(f)}</span>
                  <span class="ellipsis file-dir">{dirName(f)}</span>
                  {#if repo.conflictMarkers[f] != null}
                    {@const open = repo.conflictMarkers[f] ?? 0}
                    <span class="spacer"></span>
                    {#if open > 0}
                      <span class="row-chip conflict">{open} conflict{open === 1 ? "" : "s"}</span>
                    {:else}
                      <span class="row-chip done" title="No conflict markers left: stage the file to mark it resolved">no markers left</span>
                    {/if}
                  {/if}
                </span>
              </td>
              <td>{change(versions[f], "ours")}</td>
              <td>{change(versions[f], "theirs")}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      <div class="conflicts-actions">
        <button onclick={() => accept("ours")} disabled={!selected.length} title={`Keep ${labels.yours}'s version of the selected files`}>Accept Yours</button>
        <button onclick={() => accept("theirs")} disabled={!selected.length} title={`Keep ${labels.theirs}'s version of the selected files`}>Accept Theirs</button>
        <button class="primary" onclick={() => single && merge(single)} disabled={!single || binary}>Merge…</button>
      </div>
    </div>
  {/if}
</Modal>
