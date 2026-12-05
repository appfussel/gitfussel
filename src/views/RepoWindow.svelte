<script lang="ts" module>
  import { BranchIcon, DiffIcon, HistoryIcon, LogIcon, RemoteIcon, LfsIcon, StashesIcon, SubmoduleIcon, TagIcon, WorktreeIcon, type IconType } from "../lib/icons";
  import type { ShortcutId } from "../lib/shortcuts.svelte";

  const TABS = ["Changes", "Branches", "Log", "Reflog", "Stashes", "Tags", "Worktrees", "Remotes", "Submodules", "LFS"] as const;
  const ICONS: Record<(typeof TABS)[number], IconType> = {
    Changes: DiffIcon,
    Branches: BranchIcon,
    Log: LogIcon,
    Reflog: HistoryIcon,
    Stashes: StashesIcon,
    Tags: TagIcon,
    Worktrees: WorktreeIcon,
    Remotes: RemoteIcon,
    Submodules: SubmoduleIcon,
    LFS: LfsIcon,
  };
  export type Tab = (typeof TABS)[number];
  // "branches" is taken by the branch popup.
  const shortcutOf = (t: Tab): ShortcutId => (t === "Branches" ? "branchesView" : (t.toLowerCase() as Lowercase<Exclude<Tab, "Branches">>));
</script>

<script lang="ts">
  import Console from "../components/Console.svelte";
  import Icon from "../components/Icon.svelte";
  import OperationBanner from "../components/OperationBanner.svelte";
  import Split from "../components/Split.svelte";
  import Toolbar from "../components/Toolbar.svelte";
  import { ConsoleIcon } from "../lib/icons";
  import { api } from "../lib/api";
  import { useFlows } from "../lib/flows";
  import { usePalette } from "../lib/palette.svelte";
  import { provideRepo, useRepo, type RepoState } from "../lib/repo.svelte";
  import { shortcuts, useShortcut } from "../lib/shortcuts.svelte";
  import BranchesView from "./BranchesView.svelte";
  import ChangesView from "./ChangesView.svelte";
  import LfsView from "./LfsView.svelte";
  import LogView from "./LogView.svelte";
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
  let tab = $state<Tab>("Changes");
  let showConsole = $state(false);
  let logFocus = $state<string | null>(null);

  for (const t of TABS) useShortcut(shortcutOf(t), () => (tab = t));
  useShortcut("console", () => (showConsole = !showConsole));

  const changes = $derived(repo.status.length);
</script>

{#snippet content()}
  <main class="tab-content">
    {#if tab === "Changes"}
      <ChangesView
        onCommitted={(commit: string) => {
          logFocus = commit;
        }}
      />
    {/if}
    {#if tab === "Branches"}
      <BranchesView
        onShowLog={(commit: string) => {
          logFocus = commit;
          tab = "Log";
        }}
      />
    {/if}
    {#if tab === "Log"}<LogView focus={logFocus} />{/if}
    {#if tab === "Reflog"}
      <ReflogView
        onShowLog={(commit: string) => {
          logFocus = commit;
          tab = "Log";
        }}
      />
    {/if}
    {#if tab === "Stashes"}<StashView />{/if}
    {#if tab === "Tags"}
      <TagsView
        onShowLog={(commit: string) => {
          logFocus = commit;
          tab = "Log";
        }}
      />
    {/if}
    {#if tab === "Worktrees"}
      <WorktreesView
        onOpen={onOpenTab}
        {onSwitch}
        onShowLog={(commit: string) => {
          logFocus = commit;
          tab = "Log";
        }}
      />
    {/if}
    {#if tab === "Submodules"}<SubmodulesView onOpen={onOpenTab} />{/if}
    {#if tab === "LFS"}<LfsView />{/if}
    {#if tab === "Remotes"}
      <RemotesView
        onShowLog={(commit: string) => {
          logFocus = commit;
          tab = "Log";
        }}
      />
    {/if}
  </main>
{/snippet}

<div class="repo-window">
  <Toolbar />
  <OperationBanner
    onShowLog={(commit: string) => {
      logFocus = commit;
      tab = "Log";
    }}
  />
  <nav class="tabs">
    {#each TABS as t (t)}
      <button class={t === tab ? "tab active" : "tab"} title={shortcuts.title(t, shortcutOf(t))} onclick={() => (tab = t)}>
        <Icon of={ICONS[t]} size={14} />
        {t}
        {#if t === "Changes" && changes > 0}<span class="badge">{changes}</span>{/if}
      </button>
    {/each}
    <span class="spacer"></span>
    <button class={showConsole ? "tab active" : "tab"} title={shortcuts.title("Console", "console")} onclick={() => (showConsole = !showConsole)}>
      <Icon of={ConsoleIcon} size={14} />
      Console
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
