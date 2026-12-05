<script lang="ts" module>
  import type { NavFile } from "./FileListPopup.svelte";
  import { api, shortId, type ChangedFile, type LineHunk } from "../lib/api";
  import { normalizeEol, type FileSelection } from "../lib/hunks";

  export type DiffSource =
    /** HEAD against the working tree: what a commit of the checked files takes. */
    | { kind: "local"; path: string; oldPath: string }
    | { kind: "untracked"; path: string }
    | { kind: "conflict"; path: string }
    | { kind: "revision"; path: string; oldPath: string; before: string | null; after: string | null };

  /** Commit selection of a file in the Changes view. */
  export type DiffSelection = {
    included: boolean;
    stored?: FileSelection;
    onChange: (selection: FileSelection) => void;
  };

  /** The change set the file belongs to, for stepping to the previous/next file. */
  export type FileNav = {
    label: string;
    files: NavFile[];
    index: number;
    onSelect: (index: number) => void;
    /** Open the first file of the following change set, or the last of the preceding one. */
    nextSet?: () => void;
    previousSet?: () => void;
  };

  /** Navigation over a plain list of changed files (a commit, a stash). */
  export function changedFilesNav(label: string, files: ChangedFile[], file: ChangedFile | null, select: (file: ChangedFile) => void): FileNav {
    return {
      label,
      files: files.map((f) => ({ path: f.path, kind: f.kind })),
      index: file ? files.findIndex((f) => f.path === file.path) : -1,
      onSelect: (i) => files[i] && select(files[i]),
    };
  }

  type Texts = {
    original: string;
    modified: string;
    left: string;
    right: string;
    /** For local changes: the file as on disk and its hunks against HEAD. */
    local?: { head: string | null; current: string | null; hunks: LineHunk[] };
  };

  async function load(id: string, s: DiffSource): Promise<Texts> {
    switch (s.kind) {
      case "local": {
        const lc = await api.localChanges(id, s.path, s.oldPath === s.path ? null : s.oldPath);
        return {
          original: normalizeEol(lc.head ?? ""),
          modified: normalizeEol(lc.current ?? ""),
          left: lc.head === null ? "" : "HEAD",
          right: lc.current === null ? "Deleted" : "Working tree",
          local: lc,
        };
      }
      case "untracked":
        return { original: "", modified: (await api.worktreeFile(id, s.path)) ?? "", left: "", right: "Working tree" };
      case "conflict":
        return {
          original: (await api.fileAt(id, s.path, "HEAD")) ?? "",
          modified: (await api.worktreeFile(id, s.path)) ?? "",
          left: "HEAD",
          right: "Working tree (with conflict markers)",
        };
      case "revision":
        return {
          original: s.before ? ((await api.fileAt(id, s.oldPath, s.before)) ?? "") : "",
          modified: s.after ? ((await api.fileAt(id, s.path, s.after)) ?? "") : "",
          left: s.before ? shortId(s.before) : "",
          right: s.after ? shortId(s.after) : "",
        };
    }
  }
</script>

<script lang="ts">
  import { tick, untrack } from "svelte";
  import DiffEditor, { type DiffMode, type DiffNavigator } from "./DiffEditor.svelte";
  import FileListPopup from "./FileListPopup.svelte";
  import FileIcon from "./FileIcon.svelte";
  import Icon from "./Icon.svelte";
  import MergeDialog from "../dialogs/MergeDialog.svelte";
  import type { DiffControls } from "./diffControls";
  import { ArrowDownIcon, ArrowLeftIcon, ArrowRightIcon, ArrowUpIcon, FoldIcon } from "../lib/icons";
  import { baseName, errorMessage } from "../lib/api";
  import { freshSelection, newTexts, pickAll, pickState, revertHunk, sameHunks, type HunkPick } from "../lib/hunks";
  import { app } from "../lib/app.svelte";
  import { dialogs } from "../lib/dialogs.svelte";
  import { useRepo } from "../lib/repo.svelte";

  let { source, selection, nav }: { source: DiffSource; selection?: DiffSelection; nav?: FileNav } = $props();

  const repo = useRepo();
  const { run, notify } = app;
  let mode = $state<DiffMode>((localStorage.getItem("diffMode") as DiffMode) ?? "split");
  let texts = $state.raw<Texts | null>(null);
  let error = $state<string | null>(null);
  let collapse = $state(localStorage.getItem("diffCollapse") !== "false");
  let position = $state({ index: -1, count: 0 });
  let startAt = $state<"first" | "last">();
  let listOpen = $state(false);
  const navigator: { current: DiffNavigator | null } = { current: null };

  // The editor of the new file has jumped once its effects have run.
  $effect(() => {
    void texts;
    tick().then(() => (startAt = undefined));
  });

  const sourceKey = $derived(JSON.stringify(source));
  $effect(() => {
    const id = repo.id;
    void sourceKey;
    void repo.version;
    let alive = true;
    untrack(() => {
      error = null;
      load(id, source).then(
        // An unchanged file keeps its texts, so the editor is not rebuilt on every refresh.
        (t) => alive && JSON.stringify(t) !== JSON.stringify(texts) && (texts = t),
        (e) => alive && (error = errorMessage(e)),
      );
    });
    return () => {
      alive = false;
    };
  });

  const toggleCollapse = () => {
    collapse = !collapse;
    localStorage.setItem("diffCollapse", String(collapse));
  };

  const hasPreviousFile = $derived(!!nav && (nav.index > 0 || !!nav.previousSet));
  const hasNextFile = $derived(!!nav && ((nav.index >= 0 && nav.index < nav.files.length - 1) || !!nav.nextSet));
  const openFile = (index: number, at?: "first" | "last") => {
    if (!nav) return;
    startAt = at;
    nav.onSelect(index);
  };
  // Past the ends of the change set, continue in the neighbouring one.
  const nextFile = (at?: "first") => {
    if (!nav) return;
    if (nav.index >= 0 && nav.index < nav.files.length - 1) return openFile(nav.index + 1, at);
    startAt = at;
    nav.nextSet?.();
  };
  const previousFile = (at?: "last") => {
    if (!nav) return;
    if (nav.index > 0) return openFile(nav.index - 1, at);
    startAt = at;
    nav.previousSet?.();
  };
  // At the last change, the next one is the first change of the next file (and back).
  const nextChange = () => navigator.current?.next() || (hasNextFile && nextFile("first"));
  const previousChange = () => navigator.current?.previous() || (hasPreviousFile && previousFile("last"));
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "F7") return;
    e.preventDefault();
    if (e.shiftKey) previousChange();
    else nextChange();
  };

  const switchMode = (m: DiffMode) => {
    mode = m;
    localStorage.setItem("diffMode", m);
  };

  const local = $derived(texts?.local);
  const editable = $derived(source.kind === "local" && local?.head != null && local.current != null);
  // Only files that exist in HEAD under the same name can be committed partially.
  const pickable = $derived(editable && selection !== undefined && source.kind === "local" && source.oldPath === source.path);
  const stored = $derived(selection?.stored);
  const included = $derived(selection?.included);

  const current = $derived.by(() => {
    if (!pickable || !local?.current || included === undefined) return undefined;
    const texts = newTexts(local.current, local.hunks);
    if (stored && sameHunks(stored, local.hunks, texts)) return stored;
    return freshSelection(local.hunks, texts, included, stored);
  });

  // A stored selection for hunks that have changed since is replaced right away.
  $effect(() => {
    const next = current;
    untrack(() => {
      if (next && selection?.stored && next !== selection.stored) selection.onChange(next);
    });
  });

  const updatePick = (i: number, change: (p: HunkPick, h: LineHunk) => HunkPick) => {
    if (!current || !selection) return;
    const base = current;
    const picks = base.picks.map((p, n) => (n === i ? change(p, base.hunks[n]) : p));
    selection.onChange({ ...base, picks });
  };

  const revert = async (i: number) => {
    if (!local?.current) return;
    const id = repo.id;
    const path = source.path;
    const before = local.current;
    const after = revertHunk(before, local.hunks[i]);
    const done = await run("Roll back change", () => api.writeWorktreeFile(id, path, before, after).then(() => true));
    repo.refresh();
    if (!done) return;
    notify("success", `Rolled back a change in ${baseName(path)}`, {
      label: "Undo",
      run: () => void run("Undo rollback", () => api.writeWorktreeFile(id, path, after, before)).then(repo.refresh),
    });
  };

  const controls: DiffControls | undefined = $derived(
    local && editable
      ? {
          hunks: local.hunks,
          picks: current?.picks,
          onToggleHunk: (i) => updatePick(i, (p, h) => pickAll(h, pickState(p) !== "all")),
          onToggleLine: (i, side, offset) =>
            updatePick(i, (p) => {
              const key = side === "a" ? "deletions" : "additions";
              return { ...p, [key]: p[key].map((on, n) => (n === offset ? !on : on)) };
            }),
          onRevert: revert,
        }
      : undefined,
  );

  const resolve = (path: string) => dialogs.show(MergeDialog, (close) => ({ path, onClose: () => close() })).then(repo.refresh);
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="file-diff" onkeydown={onKeyDown}>
  <header class="panel-header">
    <div class="diff-nav">
      <button class="icon" title="Previous change (Shift+F7)" disabled={!(position.index > 0 || hasPreviousFile)} onclick={previousChange}>
        <Icon of={ArrowUpIcon} />
      </button>
      <button class="icon" title="Next change (F7)" disabled={!(position.index < position.count - 1 || hasNextFile)} onclick={nextChange}>
        <Icon of={ArrowDownIcon} />
      </button>
      {#if nav}
        <span class="diff-nav-separator"></span>
        <button class="icon" title="Previous file" disabled={!hasPreviousFile} onclick={() => previousFile()}>
          <Icon of={ArrowLeftIcon} />
        </button>
        <span class="diff-nav-files">
          <button class="link" disabled={nav.files.length < 2} onclick={() => (listOpen = !listOpen)}>
            {nav.files.length < 2 ? "1 file" : `${nav.index + 1}/${nav.files.length} files`}
          </button>
          {#if listOpen}
            <FileListPopup label={nav.label} files={nav.files} index={nav.index} onSelect={(i: number) => openFile(i)} onClose={() => (listOpen = false)} />
          {/if}
        </span>
        <button class="icon" title="Next file" disabled={!hasNextFile} onclick={() => nextFile()}>
          <Icon of={ArrowRightIcon} />
        </button>
      {/if}
      <span class="diff-nav-separator"></span>
      <button
        class="icon{collapse ? ' active' : ''}"
        title={collapse ? "Show unchanged lines" : "Fold unchanged lines"}
        aria-pressed={collapse}
        onclick={toggleCollapse}
      >
        <Icon of={FoldIcon} />
      </button>
    </div>
    <FileIcon path={source.path} />
    <span class="path">{source.path}</span>
    {#if texts}
      <span class="muted small-text diff-sides">
        {texts.left} ↔ {texts.right}
      </span>
    {/if}
    <span class="spacer"></span>
    {#if pickable && mode === "split"}<span class="muted small-text diff-hint">Click line numbers to pick single lines</span>{/if}
    {#if source.kind === "conflict"}
      <button class="primary small" onclick={() => resolve(source.path)}>Resolve…</button>
    {/if}
    <div class="segmented">
      <button class={mode === "split" ? "active" : ""} onclick={() => switchMode("split")}>Side by side</button>
      <button class={mode === "unified" ? "active" : ""} onclick={() => switchMode("unified")}>Unified</button>
    </div>
  </header>
  {#if error}<p class="error-text">{error}</p>{/if}
  {#if texts && !error}
    <DiffEditor
      original={texts.original}
      modified={texts.modified}
      {mode}
      path={source.path}
      controls={mode === "split" ? controls : undefined}
      {collapse}
      {startAt}
      {navigator}
      onPosition={(index, count) => (position = { index, count })}
    />
  {/if}
</div>
