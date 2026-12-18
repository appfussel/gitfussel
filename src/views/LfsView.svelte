<script lang="ts" module>
  /** `12.3 MB` */
  export function formatSize(bytes: number | null | undefined): string {
    if (bytes === null || bytes === undefined) return "";
    const units = ["B", "KB", "MB", "GB", "TB"];
    let n = bytes;
    let unit = 0;
    while (n >= 1024 && unit < units.length - 1) {
      n /= 1024;
      unit++;
    }
    return `${unit === 0 ? n : n.toFixed(1)} ${units[unit]}`;
  }
</script>

<script lang="ts">
  import EmptyState from "uifussel/components/EmptyState.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import RefreshButton from "uifussel/components/RefreshButton.svelte";
  import Split from "uifussel/components/Split.svelte";
  import { api, baseName, errorMessage, type LfsOverview } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { contextMenu } from "uifussel/lib/contextMenu.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { useFlows } from "../lib/flows";
  import { CopyIcon, DownloadIcon, LfsIcon, PlusIcon, SearchIcon, TrashIcon } from "../lib/icons";
  import { inRepo, openItems } from "../lib/open";
  import { usePalette } from "../lib/palette.svelte";
  import { useRepo } from "../lib/repo.svelte";

  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const { form, confirm } = dialogs;
  const flows = useFlows();
  let overview = $state.raw<LfsOverview | null>(null);
  let error = $state<string | null>(null);
  let filter = $state("");
  let pointersOnly = $state(false);

  $effect(() => {
    void repo.version;
    api.lfsOverview(id).then(
      (o) => {
        if (JSON.stringify(o) !== JSON.stringify(overview)) overview = o;
        error = null;
      },
      (e) => {
        overview = null;
        error = errorMessage(e);
      },
    );
  });

  const pointers = $derived(overview?.files.filter((f) => f.pointer).length ?? 0);
  const files = $derived.by(() => {
    const words = filter.trim().toLowerCase();
    return (overview?.files ?? []).filter((f) => (!pointersOnly || f.pointer) && (!words || f.path.toLowerCase().includes(words)));
  });
  const total = $derived((overview?.files ?? []).reduce((sum, f) => sum + (f.size ?? 0), 0));

  const track = async () => {
    const v = await form({
      title: "Track with LFS",
      fields: [{ name: "patterns", label: "Patterns, separated by spaces", placeholder: "*.psd *.wav assets/videos/**" }],
      confirm: "Track",
    });
    const patterns = String(v?.patterns ?? "").split(/\s+/).filter(Boolean);
    if (patterns.length) await flows.lfsTrack(patterns);
  };

  const untrack = async (pattern: string) => {
    if (!(await confirm(`Untrack ${pattern}`, `Remove ${pattern} from .gitattributes? Files already in LFS stay there until they are added again.`, "Untrack"))) return;
    if ((await run(`Untrack ${pattern}`, () => api.lfsUntrack(id, [pattern]).then(() => true))) === true) notify("success", `Removed ${pattern}; commit .gitattributes to share it`);
    refresh();
  };

  const download = async () => {
    if ((await run("Download LFS files", () => api.pullLfs(id).then(() => true))) === true) notify("success", "Downloaded the LFS files of the checked-out commit");
    refresh();
  };

  const setUp = async () => {
    if ((await run("Set up Git LFS", () => api.lfsTrack(id, []).then(() => true))) === true) notify("success", "Set up the LFS filters for this repository");
    refresh();
  };

  usePalette(() => [
    { label: "Track files with LFS…", group: "LFS", icon: PlusIcon, run: track },
    ...(pointers ? [{ label: "Download LFS files", group: "LFS", icon: DownloadIcon, run: download }] : []),
  ]);

  const patternMenu = (e: MouseEvent, pattern: string) =>
    contextMenu.open(e, [
      { label: "Untrack…", icon: TrashIcon, run: () => untrack(pattern) },
      { label: "Copy pattern", icon: CopyIcon, run: () => navigator.clipboard.writeText(pattern) },
    ]);

  const fileMenu = (e: MouseEvent, path: string, pointer: boolean) =>
    contextMenu.open(e, [
      ...openItems(inRepo(repo.repo.root, path), pointer && "Not downloaded yet"),
      "separator",
      { label: "Copy Path", icon: CopyIcon, run: () => navigator.clipboard.writeText(path) },
    ]);
</script>

<Split id="lfs.patterns" dir="row" initial={320} min={220}>
  {#snippet first()}
    <aside class="entry-pane">
      <div class="bar">
        <RefreshButton onclick={refresh} />
        <button class="icon" title="Track files with LFS…" onclick={track}><Icon of={PlusIcon} /></button>
        <span class="spacer"></span>
        <span class="muted small-text">.gitattributes</span>
      </div>
      {#if error}
        <p class="error-text">{error}</p>
      {:else if overview}
        {#if !overview.installed}
          <p class="lfs-hint">
            Git LFS is not installed. Install <code>git-lfs</code> from your package manager to download and store LFS files.
          </p>
        {:else if !overview.setUp && overview.patterns.length}
          <p class="lfs-hint">
            The LFS filters are not set up for this repository.
            <button class="small" onclick={setUp}>Set up</button>
          </p>
        {/if}
        {#if overview.patterns.length === 0}
          <EmptyState icon={LfsIcon} title="No LFS patterns" text="Large binary files (images, audio, models) go to LFS storage; Git only keeps a small pointer.">
            <button class="primary" onclick={track}>Track Files…</button>
          </EmptyState>
        {:else}
          <ul class="list entry-list" aria-label="LFS patterns">
            {#each overview.patterns as pattern (pattern)}
              <li class="entry-row lfs-pattern" oncontextmenu={(e) => patternMenu(e, pattern)}>
                <span class="entry-icon lfs"><Icon of={LfsIcon} /></span>
                <span class="ellipsis entry-text">{pattern}</span>
                <button class="icon lfs-untrack" title="Untrack…" onclick={() => untrack(pattern)}><Icon of={TrashIcon} size={14} /></button>
              </li>
            {/each}
          </ul>
        {/if}
      {/if}
    </aside>
  {/snippet}
  {#snippet second()}
    <div class="lfs-files">
      {#if pointers}
        <div class="reflog-undo">
          <Icon of={DownloadIcon} />
          <span class="ellipsis reflog-undo-text">
            {pointers} file{pointers === 1 ? " is" : "s are"} still a pointer, the content is not downloaded.
          </span>
          <button disabled={!overview?.installed} title={overview?.installed ? undefined : "Install git-lfs first"} onclick={download}>Download</button>
        </div>
      {/if}
      <div class="bar">
        <label class="search-box log-branches-search lfs-search">
          <Icon of={SearchIcon} />
          <input placeholder="Filter" bind:value={filter} onkeydown={(e) => e.key === "Escape" && (filter = "")} />
        </label>
        <span class="spacer"></span>
        <label class="check small-text"><input type="checkbox" bind:checked={pointersOnly} /> Not downloaded{pointers ? ` (${pointers})` : ""}</label>
        <span class="muted small-text">{overview?.files.length ?? 0} files · {formatSize(total)}</span>
      </div>
      {#if files.length}
        <ul class="list entry-list" aria-label="LFS files">
          {#each files as f (f.path)}
            <li class="entry-row lfs-file" title={f.path} oncontextmenu={(e) => fileMenu(e, f.path, f.pointer)}>
              <span class="entry-icon lfs"><Icon of={LfsIcon} /></span>
              <span class="ellipsis entry-text">{baseName(f.path)}</span>
              <span class="entry-time">
                {#if f.pointer}<span class="ref-chip gone" title="Only the pointer is checked out; Download fetches the content">pointer</span>{/if}
                {formatSize(f.size)}
              </span>
              <span class="entry-meta"><span class="ellipsis entry-path">{f.path}</span></span>
            </li>
          {/each}
        </ul>
      {:else}
        <EmptyState icon={overview?.files.length ? SearchIcon : LfsIcon} title={overview?.files.length ? "No file matches" : "No files in LFS"} />
      {/if}
    </div>
  {/snippet}
</Split>
