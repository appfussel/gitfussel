<script lang="ts" module>
  import type { NavFile } from "./FileListPopup.svelte";
  import { api, shortId, type ChangedFile, type LineHunk } from "../lib/api";
  import { normalizeEol, type FileSelection } from "../lib/hunks";

  export type DiffSource =
    /** HEAD against the working tree: what a commit of the checked files takes. */
    | { kind: "local"; path: string; oldPath: string }
    | { kind: "untracked"; path: string }
    | { kind: "conflict"; path: string }
    | { kind: "revision"; path: string; oldPath: string; before: string | null; after: string | null }
    /** A file inside a submodule, against the submodule's HEAD; read only. */
    | { kind: "submodule"; submodule: string; path: string; oldPath: string; untracked: boolean };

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
    /** The working tree file as on disk, for files that can be edited here. */
    disk?: string;
  };

  type Images = { before: string | null; after: string | null; left: string; right: string };

  async function loadImages(id: string, s: DiffSource): Promise<Images> {
    switch (s.kind) {
      case "local":
        return { before: await api.imageAt(id, s.oldPath, "HEAD"), after: await api.imageAt(id, s.path, null), left: "HEAD", right: "Working tree" };
      case "untracked":
        return { before: null, after: await api.imageAt(id, s.path, null), left: "", right: "Working tree" };
      case "conflict":
        return { before: await api.imageAt(id, s.path, "HEAD"), after: await api.imageAt(id, s.path, null), left: "HEAD", right: "Working tree" };
      case "revision":
        return {
          before: s.before ? await api.imageAt(id, s.oldPath, s.before) : null,
          after: s.after ? await api.imageAt(id, s.path, s.after) : null,
          left: s.before ? shortId(s.before) : "",
          right: s.after ? shortId(s.after) : "",
        };
      case "submodule": {
        const before = s.untracked ? null : await api.submoduleImage(id, s.submodule, s.oldPath, "HEAD");
        const after = await api.submoduleImage(id, s.submodule, s.path, null);
        return { before, after, left: before === null ? "" : "HEAD", right: after === null ? "Deleted" : "Working tree" };
      }
    }
  }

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
          disk: lc.current ?? undefined,
        };
      }
      case "untracked": {
        const disk = await api.worktreeFile(id, s.path);
        return { original: "", modified: normalizeEol(disk ?? ""), left: "", right: "Working tree", disk: disk ?? undefined };
      }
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
      case "submodule": {
        const before = s.untracked ? null : await api.submoduleFile(id, s.submodule, s.oldPath, "HEAD");
        const after = await api.submoduleFile(id, s.submodule, s.path, null);
        return {
          original: normalizeEol(before ?? ""),
          modified: normalizeEol(after ?? ""),
          left: before === null ? "" : "HEAD",
          right: after === null ? "Deleted" : "Working tree",
        };
      }
    }
  }
</script>

<script lang="ts">
  import { tick, untrack } from "svelte";
  import DiffEditor, { type DiffMode, type DiffNavigator } from "./DiffEditor.svelte";
  import FileListPopup from "./FileListPopup.svelte";
  import ImageDiff, { isImage, type ImageDiffMode } from "./ImageDiff.svelte";
  import MarkdownPreview, { isMarkdown } from "./MarkdownPreview.svelte";
  import FileIcon from "./FileIcon.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import MergeDialog from "../dialogs/MergeDialog.svelte";
  import type { DiffControls } from "./diffControls";
  import {
    ArrowDownIcon,
    ArrowLeftIcon,
    ArrowRightIcon,
    ArrowUpIcon,
    FoldIcon,
    PreviewIcon,
    SliderViewIcon,
    SplitViewIcon,
    UnifiedViewIcon,
    type IconType,
  } from "../lib/icons";
  import { baseName, errorMessage } from "../lib/api";
  import { freshSelection, newTexts, pickAll, pickState, revertHunk, sameHunks, type HunkPick } from "../lib/hunks";
  import { app } from "../lib/app.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { useRepo } from "../lib/repo.svelte";

  let { source, selection, nav }: { source: DiffSource; selection?: DiffSelection; nav?: FileNav } = $props();

  const repo = useRepo();
  const { run, notify } = app;
  let mode = $state<DiffMode>((localStorage.getItem("diffMode") as DiffMode) ?? "split");
  let texts = $state.raw<Texts | null>(null);
  let images = $state.raw<Images | null>(null);
  let imageMode = $state<ImageDiffMode>((localStorage.getItem("imageDiffMode") as ImageDiffMode) ?? "slider");
  const image = $derived(isImage(source.path));
  const markdown = $derived(isMarkdown(source.path));
  let preview = $state(localStorage.getItem("markdownPreview") === "true");
  const previewing = $derived(markdown && preview && !!texts);
  /** Pictures and the Markdown preview have no changes to step through or lines to fold. */
  const noEditor = $derived(image || previewing);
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
    const key = sourceKey;
    void repo.version;
    let alive = true;
    untrack(() => {
      error = null;
      if (image) {
        texts = null;
        position = { index: -1, count: 0 };
        loadImages(id, source).then(
          (i) => alive && JSON.stringify(i) !== JSON.stringify(images) && (images = i),
          (e) => alive && (error = errorMessage(e)),
        );
        return;
      }
      images = null;
      load(id, source).then(
        // An unchanged file keeps its texts, so the editor is not rebuilt on every refresh.
        // While it is typed in, the editor already shows the newer text.
        (t) => alive && takesLoad(key, t) && JSON.stringify(t) !== JSON.stringify(texts) && (texts = t),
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
    showPreview(false);
  };

  const showPreview = (on: boolean) => {
    preview = on;
    localStorage.setItem("markdownPreview", String(on));
  };

  const switchImageMode = (m: ImageDiffMode) => {
    imageMode = m;
    localStorage.setItem("imageDiffMode", m);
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

  /** Typing in the working tree side: what was last written, and the text waiting to be written. */
  type Edit = { id: string; path: string; key: string; written: string; crlf: boolean; pending: string | null; writing: boolean; timer: number; saving: Promise<void> };
  let edit: Edit | null = null;
  const canEdit = $derived(!image && texts?.disk !== undefined && (source.kind === "local" || source.kind === "untracked"));

  /** Whether a file read now may replace the editor: not while typed text is unsaved or is read back older. */
  const takesLoad = (key: string, t: Texts) => {
    const e = edit;
    if (!e || e.key !== key) return true;
    if (e.pending !== null || e.writing || t.disk !== e.written) return false;
    edit = null;
    return true;
  };

  // Writes are queued, so each one expects what the one before it wrote.
  const save = (e: Edit) => {
    clearTimeout(e.timer);
    e.timer = 0;
    e.saving = e.saving.then(async () => {
      if (e.pending === null) return;
      const content = e.crlf ? e.pending.replace(/\n/g, "\r\n") : e.pending;
      e.pending = null;
      if (content === e.written) return;
      e.writing = true;
      try {
        await api.writeWorktreeFile(e.id, e.path, e.written, content);
        e.written = content;
      } catch (err) {
        notify("error", `Saving ${baseName(e.path)} failed: ${errorMessage(err)}`);
        // The file on disk wins; it is shown again on the refresh.
        if (edit === e) edit = null;
      } finally {
        e.writing = false;
      }
      if (e.pending === null) repo.refresh();
    });
    return e.saving;
  };

  const onEdit = (text: string) => {
    if (texts?.disk === undefined) return;
    if (!edit || edit.key !== sourceKey) {
      const disk = texts.disk;
      edit = { id: repo.id, path: source.path, key: sourceKey, written: disk, crlf: disk.includes("\r\n"), pending: null, writing: false, timer: 0, saving: Promise.resolve() };
    }
    const e = edit;
    e.pending = text;
    clearTimeout(e.timer);
    e.timer = window.setTimeout(() => save(e), 400);
  };

  // Another file, or the view closing: what was typed is saved right away.
  $effect(() => {
    const key = sourceKey;
    untrack(() => {
      if (edit && edit.key !== key) {
        void save(edit);
        edit = null;
      }
    });
  });
  $effect(() => () => {
    if (edit) void save(edit);
    edit = null;
  });

  const onEditKey = (e: KeyboardEvent) => {
    if (!edit || !(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== "s") return;
    e.preventDefault();
    void save(edit);
  };

  const resolve = (path: string) => dialogs.show(MergeDialog, (close) => ({ path, onClose: () => close() })).then(repo.refresh);
</script>

{#snippet modeButton(label: string, icon: IconType, active: boolean, onclick: () => void, disabled = false)}
  <button class={active ? "active" : ""} title={label} aria-label={label} aria-pressed={active} {disabled} {onclick}><Icon of={icon} /></button>
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="pane file-diff" onkeydown={(e) => (onKeyDown(e), onEditKey(e))}>
  <header class="panel-header">
    <div class="bar diff-nav">
      {#if !noEditor}
        <button class="icon" title="Previous change (Shift+F7)" disabled={!(position.index > 0 || hasPreviousFile)} onclick={previousChange}>
          <Icon of={ArrowUpIcon} />
        </button>
        <button class="icon" title="Next change (F7)" disabled={!(position.index < position.count - 1 || hasNextFile)} onclick={nextChange}>
          <Icon of={ArrowDownIcon} />
        </button>
      {/if}
      {#if nav}
        {#if !noEditor}<span class="bar-separator"></span>{/if}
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
      {#if !noEditor}
        <span class="bar-separator"></span>
        <button
          class="icon{collapse ? ' active' : ''}"
          title={collapse ? "Show unchanged lines" : "Fold unchanged lines"}
          aria-pressed={collapse}
          onclick={toggleCollapse}
        >
          <Icon of={FoldIcon} />
        </button>
      {/if}
    </div>
    <FileIcon path={source.path} />
    <span class="path">{source.kind === "submodule" ? `${source.submodule}/${source.path}` : source.path}</span>
    {#if texts ?? images}
      {@const sides = (texts ?? images)!}
      <span class="muted small-text diff-sides">
        {sides.left} ↔ {sides.right}
      </span>
    {/if}
    <span class="spacer"></span>
    {#if pickable && mode === "split" && !previewing}<span class="muted small-text diff-hint">Click line numbers to pick single lines</span>{/if}
    {#if source.kind === "conflict"}
      <button class="primary small" onclick={() => resolve(source.path)}>Resolve…</button>
    {/if}
    <div class="segmented icons">
      {#if image}
        {@render modeButton("Side by side", SplitViewIcon, imageMode === "split", () => switchImageMode("split"))}
        {@render modeButton("Slider", SliderViewIcon, imageMode === "slider", () => switchImageMode("slider"), !!images && !(images.before && images.after))}
      {:else}
        {@render modeButton("Side by side", SplitViewIcon, !previewing && mode === "split", () => switchMode("split"))}
        {@render modeButton("Unified", UnifiedViewIcon, !previewing && mode === "unified", () => switchMode("unified"))}
        {#if markdown}{@render modeButton("Preview", PreviewIcon, previewing, () => showPreview(true))}{/if}
      {/if}
    </div>
  </header>
  {#if error}<p class="error-text">{error}</p>{/if}
  {#if images && !error}
    <ImageDiff before={images.before} after={images.after} beforeLabel={images.left || "Before"} afterLabel={images.right || "After"} mode={imageMode} />
  {:else if previewing && texts && !error}
    <MarkdownPreview
      before={texts.left ? texts.original : null}
      after={!texts.right || texts.right === "Deleted" ? null : texts.modified}
      beforeLabel={texts.left || "Before"}
      afterLabel={texts.right || "After"}
    />
  {:else if texts && !error}
    <DiffEditor
      original={texts.original}
      modified={texts.modified}
      {mode}
      path={source.path}
      controls={mode === "split" ? controls : undefined}
      onEdit={canEdit ? onEdit : undefined}
      {collapse}
      {startAt}
      {navigator}
      onPosition={(index, count) => (position = { index, count })}
    />
  {/if}
</div>
