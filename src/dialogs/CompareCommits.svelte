<script lang="ts">
  import Split from "../components/Split.svelte";
  import CommitDetails from "../views/log/CommitDetails.svelte";
  import { formatLogTime } from "../views/log/time";
  import type { Commit } from "../lib/api";

  let { commits }: { commits: Commit[] | null } = $props();

  let selected = $state<string | null>(null);
  $effect(() => {
    if (commits?.length) selected = commits[0].id;
  });
  const commit = $derived(commits?.find((c) => c.id === selected) ?? null);
</script>

{#if !commits}
  <p class="empty">Loading…</p>
{:else if commits.length === 0}
  <p class="empty">No commits</p>
{:else}
  <Split id="compare.commits" dir="row" initial={420} min={260} sizeSecond>
    {#snippet first()}
      <div class="commit-list">
        <table class="commits">
          <colgroup>
            <col />
            <col class="col-author" />
            <col class="col-date" />
          </colgroup>
          <tbody>
            {#each commits as c (c.id)}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
              <tr class="{c.id === selected ? 'selected' : ''}{c.parents.length > 1 ? ' merge' : ''}" onclick={() => (selected = c.id)}>
                <td class="subject compare-subject">
                  <span class="subject-text">{c.summary}</span>
                </td>
                <td class="author">{c.author}</td>
                <td class="date">{formatLogTime(c.timeMs)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/snippet}
    {#snippet second()}
      <div class="commit-details">
        {#if commit}<CommitDetails {commit} />{/if}
      </div>
    {/snippet}
  </Split>
{/if}
