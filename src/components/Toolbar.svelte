<script lang="ts">
  import MergeBranchDialog from "../dialogs/MergeBranchDialog.svelte";
  import PullDialog from "../dialogs/PullDialog.svelte";
  import PushDialog from "../dialogs/PushDialog.svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { contextMenu } from "../lib/contextMenu.svelte";
  import { dialogs } from "../lib/dialogs.svelte";
  import { FetchIcon, MergeIcon, PullIcon, PushIcon, WarnIcon } from "../lib/icons";
  import { usePush } from "../lib/push";
  import { useRepo } from "../lib/repo.svelte";
  import { shortcuts, useShortcut } from "../lib/shortcuts.svelte";
  import BranchMenu from "./BranchMenu.svelte";
  import Icon from "./Icon.svelte";

  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const { show } = dialogs;

  const fetch = async () => {
    const report = await run("Fetch", () => api.fetch(id, null));
    refresh();
    if (report) {
      repo.markFetched(report);
      const failed = report.remotes.filter((r) => r.error);
      if (failed.length) notify("error", failed.map((r) => `${r.remote}: ${r.error?.message}`).join("\n"));
      else notify("success", "Fetched all remotes");
    }
  };

  const pull = () => show(PullDialog, (close) => ({ onClose: () => close() }));
  const push = () => repo.info?.head && show(PushDialog, (close) => ({ onClose: () => close() }));
  const { pushToAll } = usePush();
  const severalRemotes = $derived(repo.remotes.length > 1);
  const pushMenu = (e: MouseEvent) =>
    severalRemotes &&
    contextMenu.open(e, [
      { label: "Push…", icon: PushIcon, disabled: blocked ?? false, run: push },
      { label: "Push to All Remotes", icon: PushIcon, disabled: blocked ?? false, run: pushToAll },
    ]);
  const merge = () => repo.info?.head && show(MergeBranchDialog, (close) => ({ onClose: () => close() }));
  const idle = (f: () => unknown) => () => !app.busy && f();
  const color = $derived(app.styleOf(repo.repo.root)?.color);

  useShortcut("fetch", idle(fetch));
  useShortcut("pull", idle(pull));
  useShortcut("push", idle(push));
  // Only with several remotes, so the palette does not offer it otherwise.
  $effect(() => {
    if (!severalRemotes) return;
    repo.commands.set("pushAll", idle(pushToAll));
    return () => repo.commands.delete("pushAll");
  });
  useShortcut("merge", idle(merge));

  /** Why the branch buttons are off, added to their tooltips. */
  const blocked = $derived(app.busy ? `Wait for: ${app.busy}` : !repo.info?.head ? "Check out a branch first (detached HEAD)" : null);
  const tip = (text: string, reason: string | null) => (reason ? `${text}\n${reason}` : text);

  // Ticks, so "fetched 3 minutes ago" stays right.
  let now = $state(Date.now());
  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(timer);
  });
  const ago = (at: number) => {
    const minutes = Math.floor((now - at) / 60_000);
    if (minutes < 1) return "just now";
    if (minutes < 60) return `${minutes} minute${minutes === 1 ? "" : "s"} ago`;
    const hours = Math.floor(minutes / 60);
    return `${hours} hour${hours === 1 ? "" : "s"} ago`;
  };
  const fetchStatus = $derived.by(() => {
    const f = repo.fetched;
    if (f.running) return "Fetching in the background…";
    const minutes = app.settings.fetchIntervalMinutes ?? 0;
    const when = f.at ? `Last fetched ${ago(f.at)}` : "Not fetched yet";
    const auto = minutes > 0 ? `, again every ${minutes} minute${minutes === 1 ? "" : "s"}` : ", background fetch is off";
    return f.error ? `${when}${auto}\nFailed: ${f.error}` : `${when}${auto}`;
  });
</script>

<header class="toolbar" class:tinted={!!color} style:--project-color={color || null}>
  <BranchMenu />
  <span class="spacer"></span>
  {#if app.busy}
    <span class="busy">
      <span class="spinner"></span>
      {app.busy}
      <button class="small" onclick={() => api.cancelOperation()}>Cancel</button>
    </span>
  {/if}
  <button class="with-icon" onclick={merge} disabled={!!app.busy || !repo.info?.head} title={tip(shortcuts.title("Merge a branch into this one", "merge"), blocked)}>
    <Icon of={MergeIcon} /> Merge
  </button>
  <div class="toolbar-group">
    <button
      class="with-icon"
      class:fetch-failed={!!repo.fetched.error}
      onclick={fetch}
      disabled={!!app.busy}
      title={tip(`${shortcuts.title("Fetch all remotes", "fetch")}\n${fetchStatus}`, app.busy ? `Wait for: ${app.busy}` : null)}
    >
      {#if repo.fetched.running}<span class="spinner small"></span>{:else}<Icon of={FetchIcon} />{/if}
      Fetch
      {#if repo.fetched.error}<span class="toolbar-warn"><Icon of={WarnIcon} size={12} /></span>{/if}
    </button>
    <button
      class="with-icon"
      onclick={pull}
      disabled={!!app.busy}
      title={tip(shortcuts.title(repo.info?.upstream ? `Pull from ${repo.info.upstream}` : "Pull", "pull"), app.busy ? `Wait for: ${app.busy}` : null)}
    >
      <Icon of={PullIcon} /> Pull
      {#if (repo.info?.behind ?? 0) > 0}<span class="toolbar-count incoming">{repo.info?.behind}</span>{/if}
    </button>
    <button class="with-icon" onclick={push} oncontextmenu={pushMenu} disabled={!!app.busy || !repo.info?.head} title={tip(shortcuts.title("Push", "push"), blocked)}>
      <Icon of={PushIcon} /> Push
      {#if (repo.info?.ahead ?? 0) > 0}<span class="toolbar-count outgoing">{repo.info?.ahead}</span>{/if}
    </button>
  </div>
</header>
