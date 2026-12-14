<script lang="ts">
  import RepoStyleDialog from "../dialogs/RepoStyleDialog.svelte";
  import { app } from "../lib/app.svelte";
  import { contextMenu } from "../lib/contextMenu.svelte";
  import { dialogs } from "../lib/dialogs.svelte";
  import { CloseIcon, CopyIcon, FolderIcon, GearIcon, HomeIcon, PlusIcon } from "../lib/icons";
  import { tabs, type RepoTab } from "../lib/tabs.svelte";
  import Icon from "./Icon.svelte";
  import RepoAvatar from "./RepoAvatar.svelte";
  import RepoMenu from "./RepoMenu.svelte";

  /** The open repositories as tabs above the window; middle click closes one, its icon switches its project. */
  let menu = $state<{ tab: RepoTab; x: number; y: number } | null>(null);

  const title = (tab: RepoTab) => tab.repo?.name ?? "New Tab";
  const colorOf = (tab: RepoTab) => (tab.repo ? app.styleOf(tab.repo.root)?.color : undefined);

  function showMenu(tab: RepoTab, el: HTMLElement) {
    const r = el.closest(".window-tab")!.getBoundingClientRect();
    tabs.select(tab);
    menu = { tab, x: Math.max(4, Math.min(r.left, window.innerWidth - 464)), y: r.bottom + 4 };
  }

  const closeAll = (keep: (t: RepoTab, i: number) => boolean) => tabs.list.filter((t, i) => !keep(t, i)).forEach((t) => tabs.close(t));

  const tabMenu = (e: MouseEvent, tab: RepoTab) => {
    const el = e.currentTarget as HTMLElement;
    const at = tabs.list.indexOf(tab);
    contextMenu.open(e, [
      { label: "Change Project…", icon: FolderIcon, run: () => showMenu(tab, el) },
      {
        label: "Project Settings…",
        icon: GearIcon,
        disabled: !tab.repo && "No repository",
        run: () => {
          if (tab.state) {
            tabs.select(tab);
            tab.state.showProjectSettings = true;
          } else if (tab.repo) dialogs.show(RepoStyleDialog, (close) => ({ root: tab.repo!.root, name: tab.repo!.name, onClose: () => close() }));
        },
      },
      { label: "New Tab", icon: PlusIcon, run: () => tabs.add() },
      { label: "Copy Path", icon: CopyIcon, disabled: !tab.repo && "No repository", run: () => tab.repo && navigator.clipboard.writeText(tab.repo.root) },
      "separator",
      { label: "Close Tab", icon: CloseIcon, run: () => tabs.close(tab) },
      { label: "Close Other Tabs", disabled: tabs.list.length < 2 && "Only tab", run: () => closeAll((t) => t === tab) },
      { label: "Close Tabs to the Right", disabled: at === tabs.list.length - 1 && "Last tab", run: () => closeAll((_, i) => i <= at) },
    ]);
  };
</script>

<nav class="window-tabs" aria-label="Open repositories">
  {#each tabs.list as tab (tab.key)}
    <div
      class="window-tab{tab === tabs.active && !tabs.settings ? ' active' : ''}"
      class:tinted={!!colorOf(tab)}
      style:--project-color={colorOf(tab) || null}
      role="tab"
      tabindex="-1"
      aria-selected={tab === tabs.active}
      title={tab.repo?.root ?? "Start screen"}
      onmousedown={(e) => e.button === 0 && tabs.select(tab)}
      onauxclick={(e) => e.button === 1 && tabs.close(tab)}
      onkeydown={(e) => e.key === "Enter" && tabs.select(tab)}
      oncontextmenu={(e) => tabMenu(e, tab)}
    >
      <button
        class="window-tab-icon{menu?.tab === tab ? ' active' : ''}"
        title="Change project"
        onmousedown={(e) => e.stopPropagation()}
        onclick={(e) => (menu?.tab === tab ? (menu = null) : showMenu(tab, e.currentTarget))}
      >
        {#if tab.repo}<RepoAvatar name={tab.repo.name} path={tab.repo.root} size={16} />{:else}<Icon of={HomeIcon} size={14} />{/if}
      </button>
      <span class="ellipsis window-tab-name">{title(tab)}</span>
      {#if tab.state?.info?.head}<span class="ellipsis window-tab-branch">{tab.state.info.head}</span>{/if}
      <button class="window-tab-close" title="Close Tab (Ctrl+W)" onmousedown={(e) => e.stopPropagation()} onclick={() => tabs.close(tab)}>
        <Icon of={CloseIcon} />
      </button>
    </div>
  {/each}
  <button class="icon window-tab-add" title="New Tab (Ctrl+T)" onclick={() => tabs.add()}><Icon of={PlusIcon} /></button>
  <span class="spacer"></span>
  <button class="window-settings{tabs.settings ? ' active' : ''}" title="Settings (Ctrl+,)" onclick={() => (tabs.settings = !tabs.settings)}>
    <Icon of={GearIcon} size={14} />
    Settings
  </button>
</nav>
{#if menu}
  {#key menu}
    <RepoMenu tab={menu.tab} x={menu.x} y={menu.y} onClose={() => (menu = null)} />
  {/key}
{/if}
