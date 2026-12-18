<script lang="ts">
  import Icon from "uifussel/components/Icon.svelte";
  import WindowTabs from "uifussel/components/WindowTabs.svelte";
  import { contextMenu } from "uifussel/lib/contextMenu.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import RepoStyleDialog from "../dialogs/RepoStyleDialog.svelte";
  import { app } from "../lib/app.svelte";
  import { CloseIcon, CopyIcon, EyeIcon, FolderIcon, HomeIcon, PlusIcon, ProjectSettingsIcon } from "../lib/icons";
  import { shortcuts } from "../lib/shortcuts.svelte";
  import { tabs, type RepoTab } from "../lib/tabs.svelte";
  import RepoAvatar from "./RepoAvatar.svelte";
  import RepoMenu from "./RepoMenu.svelte";

  /** The open repositories as tabs below the title bar; right click has everything a tab can do. */
  let menu = $state<{ tab: RepoTab; x: number; y: number } | null>(null);

  const colorOf = (tab: RepoTab) => (tab.repo ? app.styleOf(tab.repo.root)?.color : undefined);

  function showMenu(tab: RepoTab, el: HTMLElement) {
    const r = el.getBoundingClientRect();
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
        icon: ProjectSettingsIcon,
        disabled: !tab.repo && "No repository",
        run: () => {
          if (tab.state) {
            tabs.select(tab);
            tab.state.projectSettingsRequest = "show";
          } else if (tab.repo) dialogs.show(RepoStyleDialog, (close) => ({ root: tab.repo!.root, name: tab.repo!.name, onClose: () => close() }));
        },
      },
      {
        label: tab.iconOnly ? "Show Name" : "Show Icon Only",
        icon: EyeIcon,
        disabled: !tab.repo && "No repository",
        run: () => tabs.setIconOnly(tab, !tab.iconOnly),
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

<WindowTabs
  tabs={tabs.list}
  active={tabs.page ? null : tabs.active}
  key={(tab) => tab.key}
  label={(tab) => tab.repo?.name ?? "New Tab"}
  detail={(tab) => tab.state?.info?.head ?? undefined}
  tooltip={(tab) => tab.repo?.root ?? "Start screen"}
  color={colorOf}
  iconOnly={(tab) => tab.iconOnly}
  onSelect={(tab) => tabs.select(tab)}
  onClose={(tab) => tabs.close(tab)}
  onMove={(tab, to) => tabs.move(tab, to)}
  onMenu={tabMenu}
  onAdd={() => tabs.add()}
  ariaLabel="Open repositories"
  addTitle={shortcuts.title("New Tab", "newTab")}
  closeTitle={shortcuts.title("Close Tab", "closeTab")}
>
  {#snippet icon(tab)}
    {#if tab.repo}<RepoAvatar name={tab.repo.name} path={tab.repo.root} size={16} />{:else}<Icon of={HomeIcon} size={14} />{/if}
  {/snippet}
</WindowTabs>
{#if menu}
  {#key menu}
    <RepoMenu tab={menu.tab} x={menu.x} y={menu.y} onClose={() => (menu = null)} />
  {/key}
{/if}
