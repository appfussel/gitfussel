<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import Icon from "uifussel/components/Icon.svelte";
  import RepoAvatar from "../components/RepoAvatar.svelte";
  import logo from "../../src-tauri/icons/icon.svg";
  import { api, baseName, type RepoHead, type RepoInfo } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { contextMenu } from "uifussel/lib/contextMenu.svelte";
  import RepoStyleDialog from "../dialogs/RepoStyleDialog.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { BranchIcon, CloseIcon, CopyIcon, FolderIcon, OpenTabIcon, PlusIcon, RemoteIcon, SearchIcon, ThemeIcon } from "../lib/icons";
  import { openItems } from "../lib/open";
  import { shortcuts } from "../lib/shortcuts.svelte";
  import { tabs } from "../lib/tabs.svelte";

  let { onOpen, onOpened }: { onOpen: (path: string) => void; onOpened: (info: RepoInfo | undefined) => void } = $props();

  const { run } = app;
  const { form } = dialogs;
  let heads = $state<Record<string, RepoHead>>({});
  let filter = $state("");

  const openFolder = async () => {
    const dir = await open({ directory: true, title: "Open Git repository" });
    if (typeof dir === "string") onOpen(dir);
  };

  const cloneRepo = async () => {
    const values = await form({
      title: "Clone repository",
      fields: [
        { name: "url", label: "URL", placeholder: "https://github.com/user/repo.git" },
        { name: "dest", label: "Directory", placeholder: "/home/user/projects/repo" },
      ],
      confirm: "Clone",
    });
    if (!values || !values.url || !values.dest) return;
    onOpened(await run(`Clone ${values.url}`, () => api.cloneRepo(String(values.url), String(values.dest))));
  };

  const initRepo = async () => {
    const dir = await open({ directory: true, title: "Create Git repository in" });
    if (typeof dir === "string") onOpened(await run("Create repository", () => api.initRepo(dir)));
  };

  const recent = $derived(app.settings.recentRepos ?? []);
  const shown = $derived(
    recent.filter((p) => p.toLowerCase().includes(filter.toLowerCase()) || heads[p]?.branch?.toLowerCase().includes(filter.toLowerCase())),
  );
  const openPaths = $derived(new Set(tabs.list.map((t) => t.repo?.root)));

  $effect(() => {
    const paths = recent;
    if (paths.length === 0) return;
    api.repoHeads(paths).then(
      (list) => (heads = Object.fromEntries(list.map((h) => [h.path, h]))),
      () => {},
    );
  });

  /** `/home/me/projects/x` → `~/projects/x`. */
  const short = (path: string) => path.replace(/^(\/home\/[^/]+|\/Users\/[^/]+|[A-Z]:\\Users\\[^\\]+)/, "~");
  const missing = (path: string) => heads[path]?.exists === false;

  const forget = (path: string) => app.saveSettings({ ...app.settings, recentRepos: recent.filter((p) => p !== path) });

  const menu = (e: MouseEvent, path: string) =>
    contextMenu.open(e, [
      { label: "Open", icon: FolderIcon, disabled: missing(path) && "Folder not found", run: () => onOpen(path) },
      { label: "Open in New Tab", icon: OpenTabIcon, disabled: missing(path) && "Folder not found", run: () => tabs.open(path, "new") },
      "separator",
      ...openItems(path, missing(path) && "Folder not found"),
      { label: "Copy Path", icon: CopyIcon, run: () => navigator.clipboard.writeText(path) },
      {
        label: "Customize Project…",
        icon: ThemeIcon,
        run: () => dialogs.show(RepoStyleDialog, (close) => ({ root: path, name: baseName(path), onClose: () => close() })),
      },
      "separator",
      { label: "Remove from List", icon: CloseIcon, run: () => forget(path) },
    ]);
</script>

{#snippet action(icon: typeof FolderIcon, title: string, text: string, onclick: () => void)}
  <button class="welcome-action" {onclick}>
    <span class="welcome-action-icon"><Icon of={icon} size={18} /></span>
    <span class="welcome-action-title">{title}</span>
    <span class="welcome-action-text">{text}</span>
  </button>
{/snippet}

<div class="welcome">
  <div class="welcome-box">
    <header class="welcome-hero">
      <img class="welcome-logo" src={logo} alt="" />
      <div>
        <h1>gitfussel</h1>
        <p>A small Git client.</p>
      </div>
    </header>

    <div class="welcome-actions">
      {@render action(FolderIcon, "Open", "A repository on this computer", openFolder)}
      {@render action(RemoteIcon, "Clone", "Copy a repository from a URL", cloneRepo)}
      {@render action(PlusIcon, "New", "Start an empty repository", initRepo)}
    </div>

    {#if recent.length > 0}
      <section class="welcome-recent">
        <div class="welcome-recent-head">
          <h2>Recent</h2>
          {#if recent.length > 5}
            <label class="search-box welcome-filter">
              <Icon of={SearchIcon} size={14} />
              <input placeholder="Filter" bind:value={filter} onkeydown={(e) => e.key === "Escape" && (filter = "")} />
            </label>
          {/if}
        </div>
        <ul class="welcome-recent-list">
          {#each shown as path (path)}
            {@const head = heads[path]}
            <li>
              <button
                class="welcome-repo{missing(path) ? ' missing' : ''}"
                disabled={missing(path)}
                title={path}
                onclick={() => onOpen(path)}
                oncontextmenu={(e) => menu(e, path)}
              >
                <RepoAvatar name={baseName(path)} {path} size={28} />
                <span class="welcome-repo-text">
                  <span class="welcome-repo-name">
                    {baseName(path)}
                    {#if openPaths.has(path)}<span class="welcome-repo-open">open</span>{/if}
                  </span>
                  <span class="ellipsis welcome-repo-path">{missing(path) ? `${short(path)} (not found)` : short(path)}</span>
                </span>
                {#if head?.branch}
                  <span class="welcome-repo-branch" title={head.branch}><Icon of={BranchIcon} size={13} /><span>{head.branch}</span></span>
                {/if}
              </button>
              <button class="welcome-repo-forget icon" title="Remove from list" onclick={() => forget(path)}>
                <Icon of={CloseIcon} size={14} />
              </button>
            </li>
          {:else}
            <p class="welcome-empty">No repository matches</p>
          {/each}
        </ul>
      </section>
    {/if}

    <footer class="welcome-keys">
      {#each [["Find action", "palette"], ["New tab", "newTab"], ["Settings", "settings"]] as const as [label, id] (id)}
        {#if shortcuts.get(id)}
          <span>{label} <kbd>{shortcuts.get(id)}</kbd></span>
        {/if}
      {/each}
    </footer>
  </div>
</div>
