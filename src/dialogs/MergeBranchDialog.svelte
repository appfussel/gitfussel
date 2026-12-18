<script lang="ts">
  import { onMount } from "svelte";
  import EmptyState from "uifussel/components/EmptyState.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import Modal from "uifussel/components/Modal.svelte";
  import { api, formatTime, type Branch } from "../lib/api";
  import { useFlows } from "../lib/flows";
  import { BranchIcon, RemoteIcon, SearchIcon } from "../lib/icons";
  import { useRepo } from "../lib/repo.svelte";

  /** Picks a branch to merge into the current one. */
  let { onClose }: { onClose: () => void } = $props();

  const repo = useRepo();
  const { id } = repo;
  const flows = useFlows();
  const head = repo.info?.head ?? "HEAD";
  let branches = $state<Branch[]>([]);
  let filter = $state("");
  let selected = $state<string | null>(null);
  let list = $state<HTMLUListElement>();

  onMount(() => {
    api.branches(id).then(
      (b) => (branches = b.filter((x) => !x.current && !x.name.endsWith("/HEAD"))),
      () => (branches = []),
    );
  });

  // Local branches first, each part by the newest commit.
  const shown = $derived(
    branches
      .filter((b) => b.name.toLowerCase().includes(filter.toLowerCase()))
      .sort((a, b) => Number(a.remote) - Number(b.remote) || (b.lastCommitMs ?? 0) - (a.lastCommitMs ?? 0)),
  );

  $effect(() => {
    if (!selected || !shown.some((b) => b.name === selected)) selected = shown[0]?.name ?? null;
  });

  const merge = (name: string | null) => {
    if (!name) return;
    onClose();
    flows.merge(name);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const at = shown.findIndex((b) => b.name === selected);
      const next = shown[Math.min(shown.length - 1, Math.max(0, at + (e.key === "ArrowDown" ? 1 : -1)))];
      if (next) {
        selected = next.name;
        list?.querySelector(`[data-name="${CSS.escape(next.name)}"]`)?.scrollIntoView({ block: "nearest" });
      }
    } else if (e.key === "Enter") merge(selected);
    else return;
    e.preventDefault();
  };
</script>

<Modal title={`Merge into ${head}`} {onClose}>
  <div class="merge-picker">
    <label class="search-box log-branches-search">
      <Icon of={SearchIcon} />
      <!-- svelte-ignore a11y_autofocus -->
      <input autofocus placeholder="Branch to merge" bind:value={filter} onkeydown={onKeyDown} />
    </label>
    <ul class="list entry-list merge-branches" role="listbox" aria-label="Branches" bind:this={list}>
      {#each shown as b (b.name)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          class="entry-row{selected === b.name ? ' selected' : ''}"
          role="option"
          aria-selected={selected === b.name}
          data-name={b.name}
          onclick={() => (selected = b.name)}
          ondblclick={() => merge(b.name)}
        >
          <span class="entry-icon"><Icon of={b.remote ? RemoteIcon : BranchIcon} /></span>
          <span class="ellipsis entry-text">{b.name}</span>
          <span class="entry-time">{b.lastCommitMs ? formatTime(b.lastCommitMs) : ""}</span>
        </li>
      {:else}
        <EmptyState icon={SearchIcon} title="No branch matches" />
      {/each}
    </ul>
  </div>
  {#snippet footer()}
    <button onclick={onClose}>Cancel</button>
    <button class="primary" disabled={!selected} onclick={() => merge(selected)}>Merge</button>
  {/snippet}
</Modal>
