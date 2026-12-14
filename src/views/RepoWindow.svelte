<script lang="ts">
  import { untrack } from "svelte";
  import Console from "../components/Console.svelte";
  import Icon from "../components/Icon.svelte";
  import OperationBanner from "../components/OperationBanner.svelte";
  import Split from "../components/Split.svelte";
  import Toolbar from "../components/Toolbar.svelte";
  import { BranchIcon, ConsoleIcon, GearIcon } from "../lib/icons";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { useFlows } from "../lib/flows";
  import { usePalette } from "../lib/palette.svelte";
  import { provideRepo, useRepo, type RepoState } from "../lib/repo.svelte";
  import { shortcuts, useShortcut } from "../lib/shortcuts.svelte";
  import { stored } from "../lib/stored.svelte";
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
  let showConsole = $state(false);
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
  $effect(() => {
    if (!repo.showProjectSettings) return;
    tab = "Project Settings";
    repo.showProjectSettings = false;
  });
  useShortcut("console", () => (showConsole = !showConsole));
  useShortcut("projectSettings", () => (tab = "Project Settings"));

  const changes = $derived(repo.status.length);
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

<div class="repo-window">
  <Toolbar />
  <OperationBanner onShowLog={showLog} />
  <nav class="tabs">
    {#each views as t (t)}
      <button class={t === tab ? "tab active" : "tab"} title={shortcuts.title(t, shortcutOf(t))} onclick={() => (tab = t)}>
        <Icon of={VIEW_ICONS[t]} size={14} />
        {t}
        {#if t === "Changes" && changes > 0}<span class="badge">{changes}</span>{/if}
      </button>
    {/each}
    <span class="spacer"></span>
    <button class={showConsole ? "tab active" : "tab"} title={shortcuts.title("Console", "console")} onclick={() => (showConsole = !showConsole)}>
      <Icon of={ConsoleIcon} size={14} />
      Console
    </button>
    <button
      class={tab === "Project Settings" ? "tab active" : "tab"}
      title={shortcuts.title("Project Settings", "projectSettings")}
      onclick={() => (tab = "Project Settings")}
    >
      <Icon of={GearIcon} size={14} />
      Project Settings
    </button>
  </nav>
  {#if showConsole}
    <Split id="console" dir="column" initial={220} min={80} sizeSecond>
      {#snippet first()}{@render content()}{/snippet}
      {#snippet second()}<Console onClose={() => (showConsole = false)} />{/snippet}
    </Split>
  {:else}
    {@render content()}
  {/if}
</div>
