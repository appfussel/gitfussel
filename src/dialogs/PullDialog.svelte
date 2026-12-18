<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Dropdown from "uifussel/components/Dropdown.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import Modal from "uifussel/components/Modal.svelte";
  import { api, formatTime, logQuery, type Branch, type Commit, type Remote } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { useFlows } from "../lib/flows";
  import { MergeIcon, RebaseIcon, RemoteIcon } from "../lib/icons";
  import { useRepo } from "../lib/repo.svelte";
  import { stored } from "uifussel/lib/stored.svelte";

  let { onClose }: { onClose: () => void } = $props();

  const repo = useRepo();
  const { id } = repo;
  const { notify } = app;
  const flows = useFlows();
  const head = $derived(repo.info?.head ?? "HEAD");
  const initial = untrack(() => repo.info);
  const upstreamRemote = initial?.upstreamTracking?.remote ?? "";

  /** Merge or rebase, as picked last time in this repository. */
  const how = stored<"merge" | "rebase">(`pull.how:${id}`, "merge");

  let remotes = $state<Remote[]>([]);
  let branches = $state<Branch[]>([]);
  let remote = $state(upstreamRemote);
  let branch = $state(initial?.upstreamTracking?.branch ?? initial?.head ?? "");

  /** Per remote, for the picked branch name: whether it has it, what it brings and what only HEAD has. */
  type State = { exists: boolean; incoming: Commit[]; outgoing: number };
  let states = $state<Record<string, State>>({});

  onMount(() => {
    api.remotes(id).then((r) => {
      remotes = r;
      if (!r.some((x) => x.name === remote)) remote = r[0]?.name ?? "";
    });
    api.branches(id).then((b) => (branches = b));
  });

  const remoteBranches = $derived.by(() => {
    const names = branches.filter((b) => b.remote && b.name.startsWith(`${remote}/`)).map((b) => b.name.slice(remote.length + 1));
    const list = names.filter((n) => n !== "HEAD").sort((a, b) => a.localeCompare(b));
    return branch && !list.includes(branch) ? [branch, ...list] : list;
  });

  $effect(() => {
    const name = branch;
    const list = remotes.map((r) => r.name);
    const known = branches;
    if (!name || !list.length) return;
    let alive = true;
    Promise.all(
      list.map(async (r): Promise<[string, State]> => {
        const ref = `${r}/${name}`;
        if (!known.some((b) => b.remote && b.name === ref)) return [r, { exists: false, incoming: [], outgoing: 0 }];
        const [incoming, outgoing] = await Promise.all([
          api.log(id, logQuery({ range: `HEAD..${ref}`, limit: 200 })).catch(() => []),
          api.log(id, logQuery({ range: `${ref}..HEAD`, limit: 1000 })).then((c) => c.length, () => 0),
        ]);
        return [r, { exists: true, incoming, outgoing }];
      }),
    ).then((entries) => alive && (states = Object.fromEntries(entries)));
    return () => {
      alive = false;
    };
  });

  const picked = $derived(states[remote]);
  const incoming = $derived(picked?.incoming ?? []);
  const outgoing = $derived(picked?.outgoing ?? 0);

  const summary = (r: string) => {
    const s = states[r];
    if (!s) return { text: "…", kind: "" };
    if (!s.exists) return { text: `No ${branch}`, kind: "" };
    if (!s.incoming.length) return { text: "Up to date", kind: "done" };
    return { text: `↓${s.incoming.length === 200 ? "200+" : s.incoming.length}`, kind: "behind" };
  };

  const pull = async () => {
    const from = `${remote}/${branch}`;
    const rebase = how.value === "rebase";
    onClose();
    const ok = await flows.operate(`Pull ${from}`, () => api.pull(id, remote, branch, rebase).then(() => true));
    if (ok) notify("success", `Pulled ${from}${rebase ? " with rebase" : ""}`);
  };

  const pullLabel = $derived(`${how.value === "rebase" ? "Pull and rebase" : "Pull"}${remote ? ` from ${remote}` : ""}`);

  const n = (count: number, word: string) => `${count} ${word}${count === 1 ? "" : "s"}`;
</script>

{#snippet option(value: "merge" | "rebase", icon: typeof MergeIcon, title: string, text: string)}
  <label class="choice pull-how" class:on={how.value === value}>
    <input type="radio" name="pull-how" checked={how.value === value} onchange={() => (how.value = value)} />
    <Icon of={icon} />
    <span class="pull-how-text">
      <b>{title}</b>
      <span class="muted small-text">{text}</span>
    </span>
  </label>
{/snippet}

<Modal title={`Pull into ${head}`} {onClose} wide>
  <div class="push-dialog">
    <section class="push-section">
      <div class="push-section-head">
        <h3>From</h3>
        <span class="spacer"></span>
        <div class="push-target">
          <span class="muted">branch</span>
          <Dropdown value={branch} options={remoteBranches} onChange={(b) => (branch = b)} label="Branch" disabled={!remoteBranches.length} />
        </div>
      </div>
      {#if remotes.length === 0}
        <p class="muted">This repository has no remotes.</p>
      {:else}
        <ul class="push-remotes">
          {#each remotes as r (r.name)}
            {@const s = summary(r.name)}
            <li>
              <label class="choice" class:on={remote === r.name}>
                <input type="radio" name="pull-remote" checked={remote === r.name} onchange={() => (remote = r.name)} />
                <Icon of={RemoteIcon} />
                <span class="push-remote-name">{r.name}</span>
                <span class="ellipsis push-remote-url" title={r.url}>{r.url}</span>
                {#if r.name === upstreamRemote}<span class="push-remote-upstream">upstream</span>{/if}
                <span class="push-state {s.kind}">{s.text}</span>
              </label>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section class="push-section">
      <div class="push-section-head">
        <h3>Incoming commits</h3>
        <span class="push-count">{incoming.length}</span>
        <span class="spacer"></span>
        <span class="muted small-text">as of the last fetch</span>
      </div>
      <ul class="list commit-preview">
        {#each incoming as c (c.id)}
          <li>
            <code>{c.shortId}</code>
            <span class="ellipsis commit-preview-summary">{c.summary}</span>
            <span class="muted small-text">{c.author}, {formatTime(c.timeMs)}</span>
          </li>
        {/each}
        {#if incoming.length === 0}
          <li class="muted push-nothing">{picked && !picked.exists ? `${remote} has no branch ${branch}` : "Nothing new; pulling fetches first and may still find some"}</li>
        {/if}
      </ul>
    </section>

    <section class="push-section">
      <div class="push-section-head">
        <h3>How</h3>
        <span class="spacer"></span>
        {#if outgoing > 0}<span class="muted small-text">{head} has {n(outgoing, "commit")} that {remote}/{branch} does not</span>{/if}
      </div>
      <div class="pull-hows">
        {@render option(
          "merge",
          MergeIcon,
          "Merge",
          outgoing > 0 ? "Joins both lines with a merge commit." : "Moves forward; a merge commit only when both sides have new commits.",
        )}
        {@render option(
          "rebase",
          RebaseIcon,
          "Rebase",
          outgoing > 0 ? `Replays your ${n(outgoing, "commit")} on top: a straight line, new commit IDs.` : "Puts your own commits on top, for a straight line.",
        )}
      </div>
    </section>
  </div>
  {#snippet footer()}
    <span class="spacer"></span>
    <button onclick={onClose}>Cancel</button>
    <button class="primary" disabled={!remote || !branch} onclick={pull}>{pullLabel}</button>
  {/snippet}
</Modal>
