<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Dropdown from "uifussel/components/Dropdown.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import Modal from "uifussel/components/Modal.svelte";
  import { api, formatTime, logQuery, shortId, type Branch, type Commit, type Remote, type UnpushedPointer } from "../lib/api";
  import { useFlows } from "../lib/flows";
  import { OpenTabIcon, RemoteIcon } from "../lib/icons";
  import { inRepo } from "../lib/open";
  import { usePush } from "../lib/push";
  import { useRepo } from "../lib/repo.svelte";
  import { stored } from "uifussel/lib/stored.svelte";
  import { tabs } from "../lib/tabs.svelte";

  let { onClose }: { onClose: () => void } = $props();

  const repo = useRepo();
  const { id } = repo;
  const { isProtected } = useFlows();
  const { pushTo } = usePush();
  const head = $derived(repo.info?.head ?? "");
  const initial = untrack(() => repo.info);
  const upstreamRemote = initial?.upstreamTracking?.remote ?? "";

  /** The remotes pushed to last time in this repository. */
  const lastPicked = stored<string[]>(`push.remotes:${id}`, []);

  let remotes = $state<Remote[]>([]);
  let branches = $state<Branch[]>([]);
  let picked = $state<string[]>([]);
  let target = $state(initial?.upstreamTracking?.branch ?? initial?.head ?? "");
  let force = $state(false);
  let setUpstream = $state(!initial?.upstream);
  let upstreamTo = $state(upstreamRemote);
  let noVerify = $state(false);

  /** Per remote: whether the branch exists there, what it lacks and what it has that HEAD lacks. */
  type State = { exists: boolean; outgoing: Commit[]; incoming: number };
  let states = $state<Record<string, State>>({});

  onMount(() => {
    api.remotes(id).then((r) => {
      remotes = r;
      const names = r.map((x) => x.name);
      const remembered = lastPicked.value.filter((n) => names.includes(n));
      picked = remembered.length ? remembered : [upstreamRemote && names.includes(upstreamRemote) ? upstreamRemote : names[0]].filter(Boolean);
      if (!upstreamTo || !names.includes(upstreamTo)) upstreamTo = picked[0] ?? "";
    });
    api.branches(id).then((b) => (branches = b));
  });

  $effect(() => {
    const name = target.trim();
    const list = remotes.map((r) => r.name);
    const known = branches;
    if (!name || !list.length) return;
    let alive = true;
    Promise.all(
      list.map(async (remote): Promise<[string, State]> => {
        const ref = `${remote}/${name}`;
        const exists = known.some((b) => b.remote && b.name === ref);
        const [outgoing, incoming] = await Promise.all([
          api.log(id, exists ? logQuery({ range: `${ref}..HEAD`, limit: 200 }) : logQuery({ branch: "HEAD", limit: 20 })).catch(() => []),
          // Commits on the remote branch that HEAD lacks: after a rebase the old ones are still there.
          exists ? api.log(id, logQuery({ range: `HEAD..${ref}`, limit: 1000 })).then((c) => c.length, () => 0) : 0,
        ]);
        return [remote, { exists, outgoing, incoming }];
      }),
    ).then((entries) => alive && (states = Object.fromEntries(entries)));
    return () => {
      alive = false;
    };
  });

  const toggle = (remote: string) => {
    picked = picked.includes(remote) ? picked.filter((r) => r !== remote) : remotes.map((r) => r.name).filter((n) => n === remote || picked.includes(n));
    if (!picked.includes(upstreamTo)) upstreamTo = picked[0] ?? "";
  };
  const allPicked = $derived(remotes.length > 0 && picked.length === remotes.length);

  const protectedTarget = $derived(isProtected(target));
  const existing = $derived(picked.filter((r) => states[r]?.exists));
  /** Commits a picked remote does not have yet, newest first; for a new branch only, its latest commits. */
  const commits = $derived.by(() => {
    const from = existing.length ? existing : picked.slice(0, 1);
    const seen = new Map<string, Commit>();
    for (const r of from) for (const c of states[r]?.outgoing ?? []) seen.set(c.id, c);
    return [...seen.values()].sort((a, b) => (b.timeMs ?? 0) - (a.timeMs ?? 0));
  });
  const onlyNew = $derived(picked.length > 0 && existing.length === 0);
  /** Submodule pointers this push would publish before their commits are on the submodules' remotes. */
  let unpushed = $state.raw<UnpushedPointer[]>([]);
  $effect(() => {
    const name = target.trim();
    const froms = [...new Set(picked.map((r) => (states[r]?.exists ? `${r}/${name}` : null)))];
    if (!name || !froms.length) {
      unpushed = [];
      return;
    }
    let alive = true;
    Promise.all(froms.map((from) => api.unpushedPointers(id, from, "HEAD").catch(() => []))).then((lists) => {
      if (!alive) return;
      const byPath = new Map(lists.flat().map((p) => [p.path, p]));
      unpushed = [...byPath.values()];
    });
    return () => {
      alive = false;
    };
  });
  const openSubmodule = (path: string) => {
    onClose();
    tabs.open(inRepo(repo.repo.root, path), "new");
  };

  const diverged = $derived(picked.filter((r) => states[r]?.exists && states[r].incoming > 0 && states[r].outgoing.length > 0));

  const summary = (remote: string) => {
    const s = states[remote];
    if (!s) return { text: "…", kind: "" };
    if (!s.exists) return { text: "New branch", kind: "new" };
    if (s.incoming > 0 && s.outgoing.length > 0) return { text: `↑${s.outgoing.length} ↓${s.incoming}`, kind: "diverged" };
    if (s.outgoing.length === 0) return { text: "Up to date", kind: "done" };
    return { text: `↑${s.outgoing.length}`, kind: "ahead" };
  };

  const push = () => {
    const list = [...picked];
    lastPicked.value = list;
    onClose();
    pushTo(list, { target: target.trim(), force, upstream: setUpstream ? upstreamTo : null, noVerify });
  };

  const pushLabel = $derived(
    `${force ? "Force push" : "Push"}${picked.length > 1 ? ` to ${picked.length} remotes` : picked.length === 1 ? ` to ${picked[0]}` : ""}`,
  );
</script>

<Modal title={`Push ${head}`} {onClose} wide>
  <div class="push-dialog">
    <section class="push-section">
      <div class="push-section-head">
        <h3>To</h3>
        {#if remotes.length > 1}
          <button class="link" onclick={() => (picked = allPicked ? [] : remotes.map((r) => r.name))}>{allPicked ? "None" : "All remotes"}</button>
        {/if}
        <span class="spacer"></span>
        <label class="push-target">
          <span class="muted">as branch</span>
          <input bind:value={target} spellcheck="false" />
        </label>
      </div>
      {#if remotes.length === 0}
        <p class="muted">This repository has no remotes.</p>
      {:else}
        <ul class="push-remotes">
          {#each remotes as r (r.name)}
            {@const s = summary(r.name)}
            <li>
              <label class="choice" class:on={picked.includes(r.name)}>
                <input type="checkbox" checked={picked.includes(r.name)} onchange={() => toggle(r.name)} />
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

    {#if unpushed.length}
      <div class="push-diverged push-submodules">
        <span class="push-diverged-text">
          {#each unpushed as p (p.path)}
            <span class="push-submodule">
              <b>{p.path}</b> points to <code>{shortId(p.commit)}</code>, which is not on its remote yet.
              <button class="link with-icon" onclick={() => openSubmodule(p.path)}><Icon of={OpenTabIcon} size={13} /> Open to push it</button>
            </span>
          {/each}
          Push the submodule{unpushed.length === 1 ? "" : "s"} first, or others cannot check out this commit.
        </span>
      </div>
    {/if}
    {#if diverged.length}
      <div class="push-diverged{force ? ' forced' : ''}">
        <span class="push-diverged-text">
          {diverged.map((r) => `${r}/${target}`).join(" and ")}
          {diverged.length === 1 ? "has" : "have"} commits that {head} does not have.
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

    <section class="push-section">
      <div class="push-section-head">
        <h3>{onlyNew ? "New branch, latest commits" : "Commits to push"}</h3>
        {#if !onlyNew}<span class="push-count">{commits.length}</span>{/if}
      </div>
      <ul class="list commit-preview">
        {#each commits as c (c.id)}
          <li>
            <code>{c.shortId}</code>
            <span class="ellipsis commit-preview-summary">{c.summary}</span>
            <span class="muted small-text">{c.author}, {formatTime(c.timeMs)}</span>
          </li>
        {/each}
        {#if commits.length === 0}<li class="muted push-nothing">{picked.length ? "Nothing to push" : "Pick a remote"}</li>{/if}
      </ul>
    </section>

    <section class="push-options">
      <div class="push-option">
        <label>
          <input type="checkbox" bind:checked={setUpstream} disabled={!picked.length} />
          <span>Set as upstream{setUpstream && picked.length > 1 ? " on" : ""}</span>
        </label>
        {#if setUpstream && picked.length > 1}
          <Dropdown value={upstreamTo} options={picked} onChange={(r) => (upstreamTo = r)} label="Upstream remote" />
        {/if}
      </div>
      <label class="push-option" title={protectedTarget ? `${target} is a protected branch` : "Overwrites the remote branch, unless someone pushed in the meantime"}>
        <input type="checkbox" bind:checked={force} disabled={protectedTarget} />
        <span>Force with lease{protectedTarget ? " (protected branch)" : ""}</span>
      </label>
      <label class="push-option" title="Pushes without running the repository's pre-push hook">
        <input type="checkbox" bind:checked={noVerify} />
        <span>Skip pre-push hook</span>
      </label>
    </section>
  </div>
  {#snippet footer()}
    <span class="spacer"></span>
    <button onclick={onClose}>Cancel</button>
    <button class={force ? "danger" : "primary"} disabled={!picked.length || !target.trim()} onclick={push}>{pushLabel}</button>
  {/snippet}
</Modal>
