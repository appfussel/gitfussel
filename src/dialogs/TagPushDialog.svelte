<script lang="ts">
  import { untrack } from "svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import Modal from "uifussel/components/Modal.svelte";
  import { formatTime, type Commit, type Remote, type RemoteTag } from "../lib/api";
  import { RemoteIcon, TagIcon } from "../lib/icons";
  import { stored } from "uifussel/lib/stored.svelte";

  /** Push tags to one or more remotes; closes with the picked remotes and whether to force, or null. */
  let {
    id,
    names,
    commits,
    remotes,
    onRemote,
    onClose,
  }: {
    id: string;
    names: string[];
    /** The commit each tag points at, as the tags view knows it. */
    commits: Record<string, Commit | null>;
    remotes: Remote[];
    /** Tag name → remote name → the tag there, from the remote tag cache. */
    onRemote: Record<string, Record<string, RemoteTag>>;
    onClose: (result: { picked: string[]; force: boolean } | null) => void;
  } = $props();

  /** The remotes tags were pushed to last time in this repository. */
  const lastPicked = untrack(() => stored<string[]>(`tagPush.remotes:${id}`, []));
  const initial = untrack(() => {
    const remembered = lastPicked.value.filter((n) => remotes.some((r) => r.name === n));
    return remembered.length ? remembered : remotes.slice(0, 1).map((r) => r.name);
  });
  let picked = $state<string[]>(initial);
  let force = $state(false);

  const toggle = (remote: string) =>
    (picked = picked.includes(remote) ? picked.filter((r) => r !== remote) : remotes.map((r) => r.name).filter((n) => n === remote || picked.includes(n)));
  const allPicked = $derived(remotes.length > 0 && picked.length === remotes.length);

  /** Per remote: the tags it lacks, and the ones it has on another commit (a push would be rejected). */
  const stateOf = (remote: string) => {
    const missing = names.filter((n) => !onRemote[n]?.[remote]);
    const differs = names.filter((n) => {
      const there = onRemote[n]?.[remote];
      return !!there && !!commits[n] && there.commit !== commits[n]!.id;
    });
    return { missing, differs };
  };

  const summary = (remote: string) => {
    const { missing, differs } = stateOf(remote);
    if (differs.length) return { text: `${differs.length} differ${differs.length === 1 ? "s" : ""}`, kind: "diverged" };
    if (missing.length) return { text: `↑${missing.length}`, kind: "ahead" };
    return { text: "Up to date", kind: "done" };
  };

  const differing = $derived(picked.flatMap((r) => stateOf(r).differs.map((n) => `${r}/${n}`)));
  /** Newest first, like the tags view. */
  const sorted = $derived([...names].sort((a, b) => (commits[b]?.timeMs ?? 0) - (commits[a]?.timeMs ?? 0) || a.localeCompare(b)));

  const push = () => {
    lastPicked.value = [...picked];
    onClose({ picked: [...picked], force });
  };

  const title = $derived(names.length === 1 ? `Push tag ${names[0]}` : `Push ${names.length} tags`);
  const pushLabel = $derived(`${force ? "Force push" : "Push"}${picked.length > 1 ? ` to ${picked.length} remotes` : picked.length === 1 ? ` to ${picked[0]}` : ""}`);
</script>

<Modal {title} onClose={() => onClose(null)} wide>
  <div class="push-dialog">
    <section class="push-section">
      <div class="push-section-head">
        <h3>To</h3>
        {#if remotes.length > 1}
          <button class="link" onclick={() => (picked = allPicked ? [] : remotes.map((r) => r.name))}>{allPicked ? "None" : "All remotes"}</button>
        {/if}
      </div>
      <ul class="push-remotes">
        {#each remotes as r (r.name)}
          {@const s = summary(r.name)}
          <li>
            <label class="choice" class:on={picked.includes(r.name)}>
              <input type="checkbox" checked={picked.includes(r.name)} onchange={() => toggle(r.name)} />
              <Icon of={RemoteIcon} />
              <span class="push-remote-name">{r.name}</span>
              <span class="ellipsis push-remote-url" title={r.url}>{r.url}</span>
              <span class="push-state {s.kind}">{s.text}</span>
            </label>
          </li>
        {/each}
      </ul>
    </section>

    {#if differing.length}
      <div class="push-diverged{force ? ' forced' : ''}">
        <span class="push-diverged-text">
          {differing.join(" and ")}
          {differing.length === 1 ? "points" : "point"} at another commit than here.
          {force ? "The remote tag will be replaced; anyone who fetched it keeps the old one." : "The remote keeps its tag and rejects the push; force push to replace it."}
        </span>
        {#if !force}
          <button class="small" onclick={() => (force = true)}>Use Force Push</button>
        {/if}
      </div>
    {/if}

    <section class="push-section">
      <div class="push-section-head">
        <h3>Tags to push</h3>
        <span class="push-count">{names.length}</span>
      </div>
      <ul class="list commit-preview">
        {#each sorted as name (name)}
          {@const c = commits[name]}
          <li>
            <span class="push-tag"><Icon of={TagIcon} size={13} /> {name}</span>
            <span class="ellipsis commit-preview-summary">{c?.summary ?? ""}</span>
            {#if c}<span class="muted small-text">{c.shortId}, {formatTime(c.timeMs)}</span>{/if}
          </li>
        {/each}
      </ul>
    </section>

    <section class="push-options">
      <label class="push-option" title="Replaces a tag of the same name that points at another commit on the remote">
        <input type="checkbox" bind:checked={force} />
        <span>Force push</span>
      </label>
    </section>
  </div>
  {#snippet footer()}
    <span class="spacer"></span>
    <button onclick={() => onClose(null)}>Cancel</button>
    <button class={force ? "danger" : "primary"} disabled={!picked.length} onclick={push}>{pushLabel}</button>
  {/snippet}
</Modal>
