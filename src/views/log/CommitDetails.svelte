<script lang="ts" module>
  import { baseName, type ChangedFile } from "../../lib/api";

  type Dir = { name: string; path: string; dirs: Dir[]; files: ChangedFile[]; count: number };

  /** Folders of the changed files; chains of folders without files are merged (`public/img`). */
  function buildDirs(files: ChangedFile[]): Dir {
    const root: Dir = { name: "", path: "", dirs: [], files: [], count: 0 };
    for (const f of files) {
      const parts = f.path.split("/");
      let node = root;
      node.count++;
      parts.slice(0, -1).forEach((part, i) => {
        let next = node.dirs.find((d) => d.name === part);
        if (!next) node.dirs.push((next = { name: part, path: parts.slice(0, i + 1).join("/"), dirs: [], files: [], count: 0 }));
        next.count++;
        node = next;
      });
      node.files.push(f);
    }
    const compress = (d: Dir): Dir => {
      let node = { ...d, dirs: d.dirs.map(compress) };
      while (node.files.length === 0 && node.dirs.length === 1 && node.name) {
        const only = node.dirs[0];
        node = { ...only, name: `${node.name}/${only.name}` };
      }
      node.dirs.sort((a, b) => a.name.localeCompare(b.name));
      node.files.sort((a, b) => baseName(a.path).localeCompare(baseName(b.path)));
      return node;
    };
    return compress(root);
  }

  const count = (n: number) => `${n} file${n === 1 ? "" : "s"}`;
  const indent = (depth: number) => `padding-left: ${6 + depth * 18}px`;
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import FileDiff, { changedFilesNav } from "../../components/FileDiff.svelte";
  import FileIcon from "../../components/FileIcon.svelte";
  import FolderIcon from "../../components/FolderIcon.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import MenuLabel from "../../components/MenuLabel.svelte";
  import MenuToggle from "../../components/MenuToggle.svelte";
  import Modal from "uifussel/components/Modal.svelte";
  import Split from "uifussel/components/Split.svelte";
  import ViewMenu from "../../components/ViewMenu.svelte";
  import FileViewer from "../../dialogs/FileViewer.svelte";
  import { api, type Commit, type LogDetails, type LogQuery } from "../../lib/api";
  import { contextMenu } from "uifussel/lib/contextMenu.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { ChevronDown, ChevronRight, CopyIcon, DiffIcon, ExpandAllIcon, EyeIcon, FoldIcon, HistoryIcon } from "../../lib/icons";
  import { inRepo, openItems } from "../../lib/open";
  import { useRepo } from "../../lib/repo.svelte";
  import { stored } from "uifussel/lib/stored.svelte";
  import { formatLogTime } from "./time";

  /** `search` is the log's query while it looks for text in the changes; the files it is found in are marked. */
  let { commit, search = null }: { commit: Commit; search?: LogQuery | null } = $props();

  const repo = useRepo();
  const { id } = repo;
  let details = $state<LogDetails | null>(null);
  let files = $state<ChangedFile[]>([]);
  let selected = $state<string | null>(null);
  let diff = $state<ChangedFile | null>(null);
  const byDirectory = stored("log.files.groupByDirectory", true);
  let collapsed = $state<Set<string>>(new Set());
  let viewMenu = $state(false);
  let allBranches = $state(false);

  $effect(() => {
    const commitId = commit.id;
    void repo.version;
    let alive = true;
    details = null;
    selected = null;
    allBranches = false;
    api.logDetails(id, commitId).then(
      (d) => alive && (details = d),
      () => {},
    );
    api.commitFiles(id, commitId).then(
      (f) => alive && (files = f),
      () => alive && (files = []),
    );
    return () => {
      alive = false;
    };
  });

  /** Files the searched text is in. */
  let found = $state.raw<Set<string>>(new Set());
  const searchKey = $derived(search?.content ? JSON.stringify([search.content, search.textRegex, search.textMatchCase]) : null);
  $effect(() => {
    const commitId = commit.id;
    const query = searchKey ? untrack(() => search) : null;
    let alive = true;
    found = new Set();
    if (!query) return;
    api.contentFiles(id, commitId, query).then(
      (paths) => {
        if (!alive) return;
        found = new Set(paths);
        // Start on the first file with the text, unless one was picked already.
        if (!selected && paths[0]) selected = paths[0];
      },
      () => {},
    );
    return () => {
      alive = false;
    };
  });
  /** Folders with a found file inside. */
  const foundDirs = $derived(new Set([...found].flatMap((p) => p.split("/").slice(0, -1).map((_, i, parts) => parts.slice(0, i + 1).join("/")))));

  const tree = $derived(buildDirs(files));
  const ordered = $derived.by(() => {
    if (!byDirectory.value) return [...files].sort((a, b) => baseName(a.path).localeCompare(baseName(b.path)));
    const out: ChangedFile[] = [];
    const walk = (d: Dir) => {
      d.dirs.forEach(walk);
      out.push(...d.files);
    };
    walk(tree);
    return out;
  });

  const file = $derived(files.find((f) => f.path === selected) ?? null);
  const parent = $derived(commit.parents[0] ?? null);
  const history = (f: ChangedFile) => dialogs.show(FileViewer, (close) => ({ path: f.path, revision: commit.id, onClose: () => close() }));

  const allDirs = $derived.by(() => {
    const keys: string[] = [];
    const walk = (d: Dir) => d.dirs.forEach((c) => (keys.push(c.path), walk(c)));
    walk(tree);
    return keys;
  });

  const toggle = (path: string) => {
    const next = new Set(collapsed);
    if (next.has(path)) next.delete(path);
    else next.add(path);
    collapsed = next;
  };

  const onFileMenu = (e: MouseEvent, f: ChangedFile) => {
    selected = f.path;
    contextMenu.open(e, [
      { label: "Show Diff", icon: DiffIcon, run: () => (diff = f) },
      { label: "Show History and Annotations", icon: HistoryIcon, run: () => history(f) },
      "separator",
      ...openItems(inRepo(repo.repo.root, f.path)),
      { label: "Copy Path", icon: CopyIcon, run: () => navigator.clipboard.writeText(f.path) },
    ]);
  };

  const rootOpen = $derived(!collapsed.has(""));
  const onKeyDown = (e: KeyboardEvent) => {
    const i = ordered.findIndex((f) => f.path === selected);
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const next = ordered[Math.max(0, Math.min(ordered.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)))];
      if (next) selected = next.path;
    } else if ((e.key === "Enter" || (e.ctrlKey && e.key.toLowerCase() === "d")) && file) {
      e.preventDefault();
      diff = file;
    }
  };

  const lines = $derived((details?.message ?? commit.message).trim().split("\n"));
  const title = $derived(lines[0]);
  const body = $derived(lines.slice(1).join("\n").trim());
  const branches = $derived(details?.containingBranches ?? []);
  const date = $derived(commit.timeMs ? new Date(commit.timeMs) : null);
</script>

{#snippet fileRow(f: ChangedFile, depth: number, showDir: boolean)}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <li
    class="file-row{selected === f.path ? ' selected' : ''}{found.has(f.path) ? ' found' : ''}"
    style={indent(depth)}
    onclick={() => (selected = f.path)}
    ondblclick={() => (diff = f)}
    oncontextmenu={(e) => onFileMenu(e, f)}
    title={`${f.oldPath ? `${f.oldPath} → ${f.path}` : f.path}${found.has(f.path) ? "\nThe searched text is in its changes" : ""}`}
  >
    <span class="tree-chevron"></span>
    <FileIcon path={f.path} />
    <span class="file-name kind-{f.kind}">{baseName(f.path)}</span>
    {#if showDir}<span class="ellipsis file-dir">{f.path.slice(0, -baseName(f.path).length - 1)}</span>{/if}
  </li>
{/snippet}

{#snippet dirRows(d: Dir, depth: number)}
  {#each d.dirs as child (child.path)}
    {@const open = !collapsed.has(child.path)}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
    <li class="file-row dir-row{foundDirs.has(child.path) ? ' found-inside' : ''}" style={indent(depth)} onclick={() => toggle(child.path)}>
      <span class="tree-chevron"><Icon of={open ? ChevronDown : ChevronRight} /></span>
      <FolderIcon {open} />
      <span class="file-name">{child.name}</span>
      <span class="muted">{count(child.count)}</span>
    </li>
    {#if open}
      {@render dirRows(child, depth + 1)}
      {#each child.files as f (f.path)}{@render fileRow(f, depth + 1, false)}{/each}
    {/if}
  {/each}
{/snippet}

<Split id="log.message" dir="column" initial={220} min={80} sizeSecond>
  {#snippet first()}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="log-files" tabindex="-1" role="region" aria-label="Changed files" onkeydown={onKeyDown}>
      <div class="bar">
        <button class="icon" title="Show Diff (Ctrl+D)" disabled={!file} onclick={() => file && (diff = file)}>
          <Icon of={DiffIcon} />
        </button>
        <button class="icon" title="Show History" disabled={!file} onclick={() => file && history(file)}>
          <Icon of={HistoryIcon} />
        </button>
        <span class="view-options">
          <button class="icon with-arrow{viewMenu ? ' active' : ''}" title="View Options" onclick={() => (viewMenu = !viewMenu)}>
            <Icon of={EyeIcon} />
          </button>
          {#if viewMenu}
            <ViewMenu onClose={() => (viewMenu = false)}>
              <MenuLabel>Group By</MenuLabel>
              <MenuToggle checked={byDirectory.value} onClick={() => (byDirectory.value = !byDirectory.value)}>Directory</MenuToggle>
            </ViewMenu>
          {/if}
        </span>
        <span class="spacer"></span>
        <button class="icon" title="Expand All" onclick={() => (collapsed = new Set())}>
          <Icon of={ExpandAllIcon} />
        </button>
        <button class="icon" title="Collapse All" onclick={() => (collapsed = new Set(["", ...allDirs]))}>
          <Icon of={FoldIcon} />
        </button>
      </div>
      <ul class="list files">
        {#if byDirectory.value}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
          <li class="file-row dir-row" style={indent(0)} onclick={() => toggle("")}>
            <span class="tree-chevron"><Icon of={rootOpen ? ChevronDown : ChevronRight} /></span>
            <FolderIcon open={rootOpen} />
            <span class="file-name">{count(files.length)}</span>
          </li>
          {#if rootOpen}
            {@render dirRows(tree, 1)}
            {#each tree.files as f (f.path)}{@render fileRow(f, 1, false)}{/each}
          {/if}
        {:else}
          {#each ordered as f (f.path)}{@render fileRow(f, 0, true)}{/each}
        {/if}
      </ul>
    </div>
  {/snippet}
  {#snippet second()}
    <div class="log-message">
      <h3 class="log-message-title">{title}</h3>
      {#if body}<pre class="message">{body}</pre>{/if}
      <p class="log-meta">
        <code>{commit.shortId}</code> {commit.author} <span class="link-like">&lt;{commit.email}&gt;</span>{#if date}{" "}on {date.toLocaleDateString(undefined, {
            day: "2-digit",
            month: "2-digit",
            year: "2-digit",
          })} at{" "}{date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })}{/if}
      </p>
      {#if commit.committer && (commit.committer !== commit.author || commit.committerEmail !== commit.email)}
        <p class="log-meta">
          committed by {commit.committer} <span class="link-like">&lt;{commit.committerEmail}&gt;</span>{#if commit.commitTimeMs}{" "}{formatLogTime(commit.commitTimeMs)}{/if}
        </p>
      {/if}
      {#if details && details.signature && details.signature !== "N"}
        <p class="log-meta">
          Signature: {details.signature === "G" || details.signature === "U" ? "good" : details.signature} {details.signer}
        </p>
      {/if}
      {#if branches.length > 0}
        <p class="log-meta">
          In {branches.length} branch{branches.length === 1 ? "" : "es"}:{" "}{#if allBranches || branches.length <= 3}{branches.join(", ")}{:else}{branches
              .slice(0, 3)
              .join(", ")}…{" "}<button class="link" onclick={() => (allBranches = true)}>Show all</button>{/if}
        </p>
      {/if}
    </div>
  {/snippet}
</Split>
{#if diff}
  <Modal title={diff.path} wide="full" onClose={() => (diff = null)}>
    <FileDiff
      source={{
        kind: "revision",
        path: diff.path,
        oldPath: diff.oldPath ?? diff.path,
        before: diff.kind === "added" ? null : parent,
        after: diff.kind === "deleted" ? null : commit.id,
      }}
      nav={changedFilesNav("Changes", ordered, diff, (f) => {
        diff = f;
        selected = f.path;
      })}
    />
  </Modal>
{/if}
