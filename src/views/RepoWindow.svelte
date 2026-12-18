<script lang="ts">
  import { untrack } from "svelte";
  import ActivityBar from "uifussel/components/ActivityBar.svelte";
  import OperationBanner from "../components/OperationBanner.svelte";
  import Toolbar from "../components/Toolbar.svelte";
  import { BranchIcon } from "../lib/icons";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { useFlows } from "../lib/flows";
  import { usePalette } from "../lib/palette.svelte";
  import { provideRepo, useRepo, type RepoState } from "../lib/repo.svelte";
  import { shortcuts, useShortcut } from "../lib/shortcuts.svelte";
  import { stored } from "uifussel/lib/stored.svelte";
  import { shortcutOf, VIEW_ICONS, VIEWS, type View } from "../lib/views";
  import BranchesView from "./BranchesView.svelte";
  import ChangesView from "./ChangesView.svelte";
  import LfsView from "./LfsView.svelte";
  import LogView from "./LogView.svelte";
  import ProjectSettingsView from "./ProjectSettingsView.svelte";
  import RemotesView from "./RemotesView.svelte";
  import ReflogView from "./ReflogView.svelte";
  import StashView from "./StashView.svelte";
  import SubmodulesView from "./SubmodulesView.svelte";
  import TagsView from "./TagsView.svelte";
  import WorktreesView from "./WorktreesView.svelte";

  let {
    repoState,
    onSwitch,
    onOpenTab,
  }: { repoState: RepoState; onSwitch: (path: string) => void; onOpenTab: (path: string) => void } = $props();

  // The window is created again when its tab gets another repository.
  const initial = () => repoState;
  provideRepo(initial());
  const repo = useRepo();
  const flows = useFlows();

  usePalette(async () => {
    const branches = await api.branches(repo.id);
    const local = new Set(branches.filter((b) => !b.remote).map((b) => b.name));
    // A remote branch only when there is no local one of that name; checking it out creates one.
    const shown = branches.filter((b) => !b.remote || !local.has(b.name.slice(b.name.indexOf("/") + 1)));
    return shown.map((b) => ({
      label: `Checkout ${b.name}`,
      group: b.remote ? "Remote branch" : "Branch",
      icon: BranchIcon,
      disabled: b.current && "Already checked out",
      run: () => flows.checkout(b.name),
    }));
  });
  /** Views turned off in the project settings of this repository. */
  const hidden = stored<View[]>(`project.hiddenViews:${repo.id}`, []);
  const views = $derived(VIEWS.filter((v) => !hidden.value.includes(v)));
  let tab = $state<View | "Project Settings">(untrack(() => views[0] ?? "Project Settings"));
  let logFocus = $state<string | null>(null);

  const showLog = (commit: string) => {
    logFocus = commit;
    if (views.includes("Log")) tab = "Log";
    else app.notify("info", "The Log is turned off in the project settings");
  };

  // A hidden view has no shortcut and no palette entry.
  $effect(() => {
    for (const v of views) repo.commands.set(shortcutOf(v), () => (tab = v));
    return () => {
      for (const v of VIEWS) repo.commands.delete(shortcutOf(v));
    };
  });
  $effect(() => {
    if (tab !== "Project Settings" && !views.includes(tab)) tab = views[0] ?? "Project Settings";
  });
  /** The view the project settings were opened from, to go back to. */
  let beforeSettings = $state<View | null>(null);
  $effect(() => {
    const request = repo.projectSettingsRequest;
    if (!request) return;
    untrack(() => {
      if (request === "show" && tab !== "Project Settings") {
        beforeSettings = tab;
        tab = "Project Settings";
      } else if (request === "hide" && tab === "Project Settings") {
        tab = beforeSettings && views.includes(beforeSettings) ? beforeSettings : (views[0] ?? "Project Settings");
      }
    });
    repo.projectSettingsRequest = null;
  });
  $effect(() => {
    repo.projectSettingsShown = tab === "Project Settings";
  });
  useShortcut("projectSettings", () => (repo.projectSettingsRequest = "show"));

  const changes = $derived(repo.status.length);
  const color = $derived(app.styleOf(repo.repo.root)?.color);
  const viewItems = $derived(
    views.map((v) => ({
      id: v,
      icon: VIEW_ICONS[v],
      label: v,
      title: shortcuts.title(v, shortcutOf(v)),
      badge: v === "Changes" && changes > 0 ? changes : undefined,
    })),
  );
  const show = (id: string) => (tab = id as View | "Project Settings");
</script>

{#snippet content()}
  <main class="pane tab-content">
    {#if tab === "Changes"}
      <ChangesView
        onCommitted={(commit: string) => {
          logFocus = commit;
        }}
      />
    {/if}
    {#if tab === "Branches"}
      <BranchesView onShowLog={showLog} />
    {/if}
    {#if tab === "Log"}<LogView focus={logFocus} />{/if}
    {#if tab === "Reflog"}
      <ReflogView onShowLog={showLog} />
    {/if}
    {#if tab === "Stashes"}<StashView />{/if}
    {#if tab === "Tags"}
      <TagsView onShowLog={showLog} />
    {/if}
    {#if tab === "Worktrees"}
      <WorktreesView
        onOpen={onOpenTab}
        {onSwitch}
        onShowLog={showLog}
      />
    {/if}
    {#if tab === "Submodules"}<SubmodulesView onOpen={onOpenTab} />{/if}
    {#if tab === "LFS"}<LfsView />{/if}
    {#if tab === "Remotes"}<RemotesView onShowLog={showLog} />{/if}
    {#if tab === "Project Settings"}<ProjectSettingsView {hidden} />{/if}
  </main>
{/snippet}

<div class="repo-window" class:project-tinted={!!color} style:--project-color={color || null}>
  <Toolbar />
  <OperationBanner onShowLog={showLog} />
  <div class="with-bars">
    <ActivityBar side="left" items={viewItems} active={tab} onSelect={show} ariaLabel="Views" />
    <div class="bars-content">{@render content()}</div>
  </div>
</div>
