<script lang="ts">
  import { onMount, untrack } from "svelte";
  import CommandPalette from "./components/CommandPalette.svelte";
  import ContextMenuHost from "./components/ContextMenuHost.svelte";
  import DialogHost from "./components/DialogHost.svelte";
  import Icon from "./components/Icon.svelte";
  import TabBar from "./components/TabBar.svelte";
  import WindowControls from "./components/WindowControls.svelte";
  import Toasts from "./components/Toasts.svelte";
  import AskpassDialog from "./dialogs/AskpassDialog.svelte";
  import TrustDialog from "./dialogs/TrustDialog.svelte";
  import { api } from "./lib/api";
  import { app } from "./lib/app.svelte";
  import { dialogs } from "./lib/dialogs.svelte";
  import { palette } from "./lib/palette.svelte";
  import { CloseIcon, GearIcon } from "./lib/icons";
  import { shortcuts, type ShortcutId } from "./lib/shortcuts.svelte";
  import { tabs } from "./lib/tabs.svelte";
  import { checkForUpdates } from "./lib/updates";
  import RepoWindow from "./views/RepoWindow.svelte";
  import SettingsView from "./views/SettingsView.svelte";
  import Welcome from "./views/Welcome.svelte";

  /** Drops the window's own edge and round corners while it fills the screen. */
  let maximized = $state(false);
  $effect(() => void document.documentElement.classList.toggle("maximized", maximized));

  onMount(() => {
    tabs.restore();
    // Not while developing: the version there is whatever tauri.conf.json says.
    if (import.meta.env.DEV) return;
    api.getSettings().then((s) => {
      if (s.checkForUpdates !== false) checkForUpdates();
    });
  });

  // Only the shown repository loads and polls; the others catch up when they are shown again.
  // Untracked: start reads and writes the repository's state, which would start it over and over.
  $effect(() => {
    const shown = tabs.active.state;
    if (shown) return untrack(() => shown.start());
  });

  /** Shortcuts of the window; the others go to the shown repository. */
  const windowCommands: Partial<Record<ShortcutId, () => void>> = {
    newTab: () => tabs.add(),
    closeTab: () => tabs.close(tabs.active),
    nextTab: () => tabs.cycle(1),
    previousTab: () => tabs.cycle(-1),
    settings: () => (tabs.settings = !tabs.settings),
    refresh: () => tabs.active.state?.refresh(),
    palette: () => (palette.open = !palette.open),
  };
  const command = (id: ShortcutId) => windowCommands[id] ?? (tabs.settings ? undefined : tabs.active.state?.commands.get(id));

  // Shift pressed twice, with nothing else in between, opens the palette (as in IntelliJ).
  const DOUBLE_SHIFT_MS = 400;
  let lastShift = 0;
  let shiftAlone = false;

  function onKeyUp(e: KeyboardEvent) {
    if (e.key !== "Shift" || !shiftAlone) return;
    shiftAlone = false;
    const now = e.timeStamp;
    if (now - lastShift > DOUBLE_SHIFT_MS) {
      lastShift = now;
      return;
    }
    lastShift = 0;
    if (dialogs.open.length > 0 || shortcuts.recording) return;
    palette.open = !palette.open;
  }

  function onKeyDown(e: KeyboardEvent) {
    // Shift as part of a combination or a capital letter does not count.
    shiftAlone = e.key === "Shift" && !e.repeat && !e.ctrlKey && !e.altKey && !e.metaKey;
    if (e.key !== "Shift") lastShift = 0;
    if (dialogs.open.length > 0 || shortcuts.recording || e.defaultPrevented) return;
    if (e.key === "Escape" && tabs.settings) {
      tabs.settings = false;
      return;
    }
    const id = shortcuts.match(e);
    // The palette's own keys go to its input; only its shortcut closes it again.
    if (palette.open && id !== "palette") return;
    const run = id && command(id);
    if (run) {
      e.preventDefault();
      run();
      return;
    }
    // Ctrl+1 to 8 pick a tab, Ctrl+9 the last one.
    if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && /^Digit[1-9]$/.test(e.code)) {
      e.preventDefault();
      const n = Number(e.code.slice(5));
      tabs.select(tabs.list[n === 9 ? tabs.list.length - 1 : Math.min(n, tabs.list.length) - 1]);
    } else if (e.key === "F5") {
      // The page itself must not reload, even with Refresh moved to another key.
      e.preventDefault();
    }
  }
</script>

<svelte:window onkeydown={onKeyDown} onkeyup={onKeyUp} onmousedown={() => ((lastShift = 0), (shiftAlone = false))} />

<div class="app-window">
  <header class="window-bar" data-tauri-drag-region="deep">
    <TabBar />
    <WindowControls bind:maximized />
  </header>
  {#each tabs.list as tab (tab.key)}
    <div class="window-page" hidden={tab !== tabs.active || tabs.settings}>
      {#if !tab.repo}
        <Welcome onOpen={(path) => tabs.open(path, tab)} onOpened={(info) => tabs.opened(info, tab)} />
      {:else if !tab.repo.trusted}
        <TrustDialog
          repo={tab.repo}
          onTrust={async () => {
            await app.run("Trust repository", () => api.trustRepo(tab.repo!.id));
            tabs.trust(tab);
          }}
          onCancel={() => tabs.close(tab)}
        />
      {:else if tab.state}
        {#key tab.state}
          <RepoWindow
            repoState={tab.state}
            onSwitch={(path) => tabs.open(path, tab)}
            onOpenTab={(path) => tabs.open(path, "new")}
          />
        {/key}
      {/if}
    </div>
  {/each}
  {#if tabs.settings}
    <div class="window-page settings-window">
      <div class="settings-window-header">
        <h2><Icon of={GearIcon} /> Settings</h2>
        <span class="spacer"></span>
        <button class="icon" title="Close (Esc)" onclick={() => (tabs.settings = false)}><Icon of={CloseIcon} size={14} /></button>
      </div>
      <SettingsView />
    </div>
  {/if}
</div>
<DialogHost />
<ContextMenuHost />
<CommandPalette {command} />
<AskpassDialog />
<Toasts />
