<script lang="ts" module>
  import type { RebaseAction } from "../lib/api";

  type Row = { commit: string; shortId: string; summary: string; message: string; action: RebaseAction; edited: boolean };

  const ACTIONS: RebaseAction[] = ["pick", "reword", "edit", "squash", "fixup", "drop"];
</script>

<script lang="ts">
  import Modal from "../components/Modal.svelte";
  import { api, logQuery } from "../lib/api";
  import { useFlows } from "../lib/flows";
  import { app } from "../lib/app.svelte";
  import { useRepo } from "../lib/repo.svelte";

  /** Interactive rebase of `base..HEAD`; `base` null rebases from the root. */
  let { base, onClose }: { base: string | null; onClose: () => void } = $props();

  const repo = useRepo();
  const { notify } = app;
  const flows = useFlows();
  let rows = $state<Row[]>([]);

  $effect(() => {
    const query = base ? logQuery({ range: `${base}..HEAD`, limit: 500 }) : logQuery({ branch: "HEAD", limit: 500 });
    api.log(repo.id, query).then((commits) => {
      rows = commits
        .filter((c) => c.parents.length < 2)
        .reverse()
        .map((c) => ({ commit: c.id, shortId: c.shortId, summary: c.summary, message: c.message, action: "pick", edited: false }));
    });
  });

  const update = (i: number, patch: Partial<Row>) => (rows = rows.map((row, j) => (j === i ? { ...row, ...patch } : row)));
  const move = (i: number, by: number) => {
    const j = i + by;
    if (j < 0 || j >= rows.length) return;
    const next = rows.slice();
    [next[i], next[j]] = [next[j], next[i]];
    rows = next;
  };

  const firstMelds = $derived(rows[0] && (rows[0].action === "squash" || rows[0].action === "fixup"));

  const start = async () => {
    onClose();
    const entries = rows.map((r) => ({ commit: r.commit, action: r.action, message: r.action === "reword" && r.edited ? r.message : null }));
    const ok = await flows.operate("Interactive rebase", () => api.interactiveRebase(repo.id, base, entries).then(() => true));
    if (ok) notify("success", "Rebase finished");
  };
</script>

<Modal title="Interactive rebase" {onClose} wide>
  {#snippet footer()}
    {#if firstMelds}<span class="error-text">The first commit cannot be squashed or fixed up.</span>{/if}
    <span class="spacer"></span>
    <button onclick={onClose}>Cancel</button>
    <button class="primary" disabled={rows.length === 0 || firstMelds} onclick={start}>Start rebasing</button>
  {/snippet}
  <p class="muted small-text">Oldest commit first. Merge commits are not shown.</p>
  <table class="rebase-table">
    <tbody>
      {#each rows as r, i (r.commit)}
        <tr class={r.action === "drop" ? "dropped" : undefined}>
          <td>
            <select value={r.action} onchange={(e) => update(i, { action: e.currentTarget.value as RebaseAction })}>
              {#each ACTIONS as a (a)}
                <option>{a}</option>
              {/each}
            </select>
          </td>
          <td>
            <code>{r.shortId}</code>
          </td>
          <td class="rebase-message">
            {#if r.action === "reword"}
              <textarea rows={2} value={r.message} oninput={(e) => update(i, { message: e.currentTarget.value, edited: true })}></textarea>
            {:else}
              {r.summary}
            {/if}
          </td>
          <td class="nowrap">
            <button class="icon" onclick={() => move(i, -1)} disabled={i === 0} aria-label="Move up">↑</button>
            <button class="icon" onclick={() => move(i, 1)} disabled={i === rows.length - 1} aria-label="Move down">↓</button>
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</Modal>
