<script lang="ts" module>
  import { baseName } from "../lib/api";
  import type { ChangeKind, FileStatus } from "../lib/api";

  type Group = "conflicts" | "staged" | "unstaged" | "untracked" | "submodules" | "ignored";
  type Entry = { group: Group; file: FileStatus; kind: ChangeKind };

  const GROUP_LABEL: Record<Group, string> = {
    conflicts: "Conflicts",
    staged: "Staged",
    unstaged: "Changes",
    untracked: "Unversioned files",
    submodules: "Submodules",
    ignored: "Ignored files",
  };

  const ORDER: Group[] = ["conflicts", "staged", "unstaged", "untracked", "submodules", "ignored"];
  /** Groups whose files can be checked for the commit. */
  const checkable = (g: Group) => g !== "conflicts" && g !== "ignored";
  /** Rows added per frame, so a long list comes in bit by bit instead of freezing the window. */
  const ROWS_PER_FRAME = 300;
  /** Paths per git call when staging, unstaging or rolling back many files, for the progress. */
  const PATHS_PER_PART = 1000;

  /** Extension of a path in lower case (`d.ts` stays `ts`); `/` for folders, empty without one. */
  function fileType(path: string): string {
    if (path.endsWith("/")) return "/";
    const name = baseName(path);
    const dot = name.lastIndexOf(".");
    return dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
  }

  const TYPE_NAMES: Record<string, string> = {
    ts: "TypeScript",
    tsx: "TypeScript JSX",
    js: "JavaScript",
    mjs: "JavaScript",
    cjs: "JavaScript",
    jsx: "JavaScript JSX",
    vue: "Vue.js",
    json: "JSON",
    md: "Markdown",
    css: "CSS",
    scss: "SCSS",
    html: "HTML",
    rs: "Rust",
    toml: "TOML",
    yml: "YAML",
    yaml: "YAML",
    svg: "SVG",
    png: "Image",
    jpg: "Image",
    jpeg: "Image",
    gif: "Image",
    webp: "Image",
    kt: "Kotlin",
    kts: "Kotlin Script",
    java: "Java",
    py: "Python",
    sh: "Shell Script",
    xml: "XML",
    txt: "Text",
    lock: "Lock File",
  };

  function typeLabel(type: string): string {
    if (type === "/") return "Folders";
    if (!type) return "Other";
    return TYPE_NAMES[type] ?? type.toUpperCase();
  }

  /** Entries grouped by the name of their file type (`.js` and `.mjs` share one), sorted by it. */
  function byType<T extends { file: { relPath: string } }>(entries: T[]): [string, T[]][] {
    const map = new Map<string, T[]>();
    for (const e of entries) {
      const label = typeLabel(fileType(e.file.relPath));
      map.set(label, [...(map.get(label) ?? []), e]);
    }
    return [...map].sort(([a], [b]) => a.localeCompare(b));
  }
</script>

<script lang="ts">
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { untrack } from "svelte";
  import CommitBox from "../components/CommitBox.svelte";
  import FileDiff, { type DiffSelection, type DiffSource, type FileNav } from "../components/FileDiff.svelte";
  import EmptyState from "uifussel/components/EmptyState.svelte";
  import FileIcon from "../components/FileIcon.svelte";
  import FolderIcon from "../components/FolderIcon.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import RefreshButton from "uifussel/components/RefreshButton.svelte";
  import MenuLabel from "../components/MenuLabel.svelte";
  import MenuToggle from "../components/MenuToggle.svelte";
  import Modal from "uifussel/components/Modal.svelte";
  import Split from "uifussel/components/Split.svelte";
  import SubmoduleChange from "../components/SubmoduleChange.svelte";
  import ViewMenu from "../components/ViewMenu.svelte";
  import FileViewer from "../dialogs/FileViewer.svelte";
  import { sideLabels } from "../dialogs/ConflictsDialog.svelte";
  import MergeDialog from "../dialogs/MergeDialog.svelte";
  import PatchPreview from "../dialogs/PatchPreview.svelte";
  import { api, dirName, shortId, type Submodule } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import { contextMenu, type MenuItem } from "uifussel/lib/contextMenu.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { useFlows } from "../lib/flows";
  import { partialCommit, selectionState, type FileSelection } from "../lib/hunks";
  import {
    ApplyPatchIcon,
    ArrowLeftIcon,
    ArrowRightIcon,
    CheckIcon,
    ChevronDown,
    ChevronRight,
    CommitIcon,
    DiffIcon,
    ExpandAllIcon,
    EyeIcon,
    FoldIcon,
    HistoryIcon,
    IgnoreIcon,
    LfsIcon,
    MergeIcon,
    MinusIcon,
    OpenTabIcon,
    PatchIcon,
    PlusIcon,
    RollbackIcon,
    StashIcon,
    SubmoduleIcon,
  } from "../lib/icons";
  import { inRepo, openItems } from "../lib/open";
  import { tabs } from "../lib/tabs.svelte";
  import { useOperation } from "../lib/operation.svelte";
  import { usePalette } from "../lib/palette.svelte";
  import { useRepo } from "../lib/repo.svelte";
  import { stored } from "uifussel/lib/stored.svelte";

  let { onCommitted }: { onCommitted: (commit: string) => void } = $props();

  const repo = useRepo();
  const flows = useFlows();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const { confirm, form, show } = dialogs;
  let selected = $state<{ group: Group; path: string } | null>(null);
  let multi = $state.raw<Set<string>>(new Set());
  let included = $state.raw<Set<string>>(new Set());
  // Files with only some of their changes picked in the diff.
  let selections = $state.raw<Map<string, FileSelection>>(new Map());
  let known = new Set<string>();
  let collapsed = $state.raw<Set<Group>>(new Set());
  let collapsedDirs = $state.raw<Set<string>>(new Set());
  const byDirectory = stored("changes.groupByDirectory", false);
  const byFileType = stored("changes.groupByFileType", false);
  const showIgnored = stored("changes.showIgnored", false);
  let ignored = $state.raw<FileStatus[]>([]);
  let viewMenu = $state(false);
  let diffWindow = $state(false);

  $effect(() => {
    repo.version;
    if (!showIgnored.value) {
      ignored = [];
      return;
    }
    let alive = true;
    api.ignoredFiles(id).then(
      (files) => alive && (ignored = files),
      () => alive && (ignored = []),
    );
    return () => {
      alive = false;
    };
  });

  let submodules = $state.raw<Submodule[]>([]);
  $effect(() => {
    repo.version;
    let alive = true;
    api.submodules(id).then(
      (list) => alive && (submodules = list),
      () => alive && (submodules = []),
    );
    return () => {
      alive = false;
    };
  });
  const submoduleAt = $derived(new Map(submodules.map((s) => [s.path, s])));

  /**
   * Whether a commit can take the submodule's entry: it points at another commit than the index,
   * or that is staged already. Edits inside it alone are committed in the submodule itself.
   */
  const recordable = (file: FileStatus) => {
    const sub = submoduleAt.get(file.relPath);
    return !sub || file.staged !== null || (sub.current !== null && sub.current !== sub.recorded);
  };
  const statusAt = $derived(new Map(repo.status.map((f) => [f.relPath, f])));
  const committable = (path: string) => {
    const file = statusAt.get(path);
    return !file || recordable(file);
  };

  /** The commit a commit here would point the submodule to. */
  const pointerTo = (file: FileStatus) => {
    const sub = submoduleAt.get(file.relPath);
    return sub ? shortId(sub.current ?? sub.recorded) : "";
  };

  const groups = $derived.by(() => {
    const out: Record<Group, Entry[]> = { conflicts: [], staged: [], unstaged: [], untracked: [], submodules: [], ignored: [] };
    for (const file of repo.status) {
      if (file.unstaged === "conflicted") {
        out.conflicts.push({ group: "conflicts", file, kind: "conflicted" });
        continue;
      }
      if (submoduleAt.has(file.relPath)) {
        out.submodules.push({ group: "submodules", file, kind: file.unstaged ?? file.staged ?? "modified" });
        continue;
      }
      if (file.staged) out.staged.push({ group: "staged", file, kind: file.staged });
      if (file.unstaged === "untracked") out.untracked.push({ group: "untracked", file, kind: "untracked" });
      else if (file.unstaged && file.unstaged !== "ignored") out.unstaged.push({ group: "unstaged", file, kind: file.unstaged });
    }
    for (const file of ignored) out.ignored.push({ group: "ignored", file, kind: "ignored" });
    return out;
  });

  // How many rows are shown so far; it grows every frame until all are there.
  let shown = $state(ROWS_PER_FRAME);
  const rowCount = $derived(ORDER.reduce((n, g) => n + (collapsed.has(g) ? 0 : groups[g].length), 0));
  $effect(() => {
    if (shown >= rowCount) return;
    const frame = requestAnimationFrame(() => (shown += ROWS_PER_FRAME));
    return () => cancelAnimationFrame(frame);
  });
  /** The first `shown` rows of the open groups, in the order they are listed. */
  const visible = $derived.by(() => {
    let left = shown;
    const out = {} as Record<Group, Entry[]>;
    for (const g of ORDER) {
      out[g] = left > 0 ? groups[g].slice(0, left) : [];
      if (!collapsed.has(g)) left -= groups[g].length;
    }
    return out;
  });
  // Many changed files at once (staging all of them, say) come in bit by bit again. Before the
  // DOM update, or the whole list would be drawn once first.
  let lastStatus = new Map<string, FileStatus>();
  $effect.pre(() => {
    const status = repo.status;
    untrack(() => {
      let changed = 0;
      for (const f of status) {
        const old = lastStatus.get(f.relPath);
        if (!old || old.staged !== f.staged || old.unstaged !== f.unstaged) changed++;
      }
      if (changed > ROWS_PER_FRAME) shown = ROWS_PER_FRAME;
      lastStatus = statusAt;
    });
  });

  // A status read that takes a while shows a spinner instead of the refresh button.
  let slowRead = $state(false);
  $effect(() => {
    if (!repo.loading) {
      slowRead = false;
      return;
    }
    const timer = setTimeout(() => (slowRead = true), 400);
    return () => clearTimeout(timer);
  });

  // Tracked changes start included in the commit, unversioned files excluded; choices on
  // files that stay changed are kept.
  $effect(() => {
    const status = repo.status;
    untrack(() => {
      const paths = new Set(status.map((f) => f.relPath));
      const next = new Set([...included].filter((p) => paths.has(p)));
      for (const f of status) {
        if (known.has(f.relPath)) continue;
        // A moved submodule pointer is taken on purpose only, unless it is staged already.
        if (submoduleAt.has(f.relPath) && !f.staged) continue;
        const tracked = f.staged !== null || (f.unstaged !== null && f.unstaged !== "untracked" && f.unstaged !== "ignored");
        if (tracked && f.unstaged !== "conflicted") next.add(f.relPath);
      }
      included = next;
      known = paths;
      if (!Array.from(selections.keys()).every((p) => paths.has(p))) selections = new Map([...selections].filter(([p]) => paths.has(p)));
    });
  });

  // The submodule list loads after the status: pointers ticked by default before it came are unticked again.
  $effect(() => {
    const at = submoduleAt;
    untrack(() => {
      const auto = repo.status.filter((f) => at.has(f.relPath) && !f.staged && included.has(f.relPath) && !chosen.has(f.relPath));
      if (auto.length) included = new Set([...included].filter((p) => !auto.some((f) => f.relPath === p)));
    });
  });

  /** Paths ticked or unticked by hand. */
  const chosen = new Set<string>();

  const setInclusion = (paths: string[], on: boolean) => {
    for (const p of paths) chosen.add(p);
    const next = new Set(included);
    for (const p of paths) {
      if (on) next.add(p);
      else next.delete(p);
    }
    included = next;
    if (paths.some((p) => selections.has(p))) {
      const map = new Map(selections);
      for (const p of paths) map.delete(p);
      selections = map;
    }
  };

  const fileState = (path: string): "all" | "none" | "some" => {
    if (!included.has(path) || !committable(path)) return "none";
    const s = selections.get(path);
    return s ? selectionState(s) : "all";
  };

  // Picking hunks or lines in the diff: everything or nothing turns into the plain checkbox.
  const pickChanges = (path: string, selection: FileSelection) => {
    const state = selectionState(selection);
    if (state !== "some") return setInclusion([path], state === "all");
    if (!included.has(path)) included = new Set(included).add(path);
    selections = new Map(selections).set(path, selection);
  };

  $effect(() => {
    if (selected && !groups[selected.group].some((e) => e.file.relPath === selected?.path)) selected = null;
  });

  const key = (e: Entry) => `${e.group}:${e.file.relPath}`;
  const targets = (e: Entry): string[] => {
    const k = key(e);
    if (multi.has(k)) return [...multi].map((c) => c.slice(c.indexOf(":") + 1));
    return [e.file.relPath];
  };

  const act = async (label: string, f: () => Promise<unknown>) => {
    await run(label, f);
    multi = new Set();
    refresh();
  };

  const stage = (paths: string[]) => act(`Stage ${paths.length} file(s)`, () => app.inParts(paths, PATHS_PER_PART, (part) => api.stage(id, part)));
  const unstage = (paths: string[]) => act(`Unstage ${paths.length} file(s)`, () => app.inParts(paths, PATHS_PER_PART, (part) => api.unstage(id, part)));
  const operation = useOperation();
  const sides = $derived(sideLabels(operation.current?.sides));
  const acceptSide = async (paths: string[], side: "ours" | "theirs") => {
    const label = side === "ours" ? sides.yours : sides.theirs;
    const text = `Keep the version of ${label} in ${paths.length} files? Changes you made to them are replaced.`;
    if (paths.length > 1 && !(await confirm(`Accept ${label}`, text, `Accept ${label}`, true))) return;
    await act(`Accept ${label} for ${paths.length} file(s)`, () => api.acceptConflictSide(id, paths, side));
  };
  const discard = async (paths: string[]) => {
    if (await confirm("Rollback changes", `Discard all local changes in ${paths.length} file(s)? Unversioned files are deleted.`, "Rollback", true)) {
      await act(`Rollback ${paths.length} file(s)`, () => app.inParts(paths, PATHS_PER_PART, (part) => api.discard(id, part)));
    }
  };
  const stash = async (paths: string[], untracked: boolean) => {
    const values = await form({
      title: `Stash ${paths.length} file(s)`,
      fields: [
        { name: "message", label: "Message" },
        { name: "untracked", label: "Include unversioned files", type: "checkbox", value: untracked },
        { name: "keepIndex", label: "Keep index", type: "checkbox" },
      ],
      confirm: "Stash",
    });
    if (values) await act("Stash", () => api.stashPush(id, String(values.message) || null, Boolean(values.untracked), Boolean(values.keepIndex), paths));
  };
  /** The commit box's Stash: the checked files, with the message the commit would get. */
  const stashChecked = async (message: string) => {
    const checked = repo.status.filter((f) => fileState(f.relPath) !== "none");
    if (!checked.length) return;
    const paths = checked.map((f) => f.relPath);
    const untracked = checked.some((f) => f.unstaged === "untracked");
    const done = await run(`Stash ${paths.length} file(s)`, () => api.stashPush(id, message, untracked, false, paths));
    selections = new Map();
    multi = new Set();
    refresh();
    if (done !== undefined) notify("success", `Stashed ${paths.length} file${paths.length === 1 ? "" : "s"}`);
  };
  const applyPatch = async () => {
    const file = await open({ title: "Apply patch", filters: [{ name: "Patch", extensions: ["patch", "diff"] }] });
    if (typeof file !== "string") return;
    const preview = await run("Read patch", () => api.patchPreview(id, file));
    if (!preview) return;
    if (!(await show(PatchPreview, (close: (go: boolean) => void) => ({ file, files: preview, close })))) return;
    const outcome = await run("Apply patch", () => api.applyPatch(id, file));
    refresh();
    if (outcome?.conflicts.length) notify("error", `Patch applied with conflicts in ${outcome.conflicts.length} file(s)`);
    else if (outcome) notify("success", `Patch applied to ${outcome.applied.length} file(s)`);
  };
  const createPatch = async (paths: string[]) => {
    if (!paths.length) return;
    const dest = await save({ title: "Create patch", defaultPath: "changes.patch", filters: [{ name: "Patch", extensions: ["patch", "diff"] }] });
    if (!dest) return;
    const what = `${paths.length} file${paths.length === 1 ? "" : "s"}`;
    if ((await run("Create patch", () => api.exportPatch(id, paths, dest).then(() => true))) === true) notify("success", `Patch of ${what} saved to ${dest}`);
  };

  /** Adds the files, their folders or their extension to `.gitignore` or to this clone's exclude file. */
  const ignore = async (paths: string[]) => {
    const [first] = paths;
    const folderOf = (p: string) => (p.endsWith("/") ? p : dirName(p) ? `${dirName(p)}/` : "");
    const folders = [...new Set(paths.map(folderOf))];
    const exts = new Set(paths.map((p) => (p.endsWith("/") ? "" : (/\.([^./]+)$/.exec(p)?.[1] ?? ""))));
    const ext = exts.size === 1 ? [...exts][0] : "";
    const patterns: Record<string, string[]> = { files: paths.map((p) => `/${p}`) };
    const options = [
      { value: "files", label: paths.length === 1 ? `This ${first.endsWith("/") ? "folder" : "file"}: /${first}` : `These ${paths.length} files` },
    ];
    if (!folders.includes("") && folders.some((f) => !paths.includes(f))) {
      patterns.folders = folders.map((f) => `/${f}`);
      options.push({ value: "folders", label: folders.length === 1 ? `Its folder: /${folders[0]}` : `Their ${folders.length} folders` });
    }
    if (ext) {
      patterns.ext = [`*.${ext}`];
      options.push({ value: "ext", label: `Every *.${ext} file` });
    }
    const v = await form({
      title: paths.length === 1 ? `Ignore ${baseName(first.replace(/\/$/, ""))}` : `Ignore ${paths.length} files`,
      fields: [
        { name: "what", label: "Ignore", type: "select", value: "files", options },
        {
          name: "where",
          label: "Add to",
          type: "select",
          value: "shared",
          options: [
            { value: "shared", label: ".gitignore (committed, for everyone)" },
            { value: "local", label: ".git/info/exclude (only this clone)" },
          ],
        },
      ],
      confirm: "Ignore",
    });
    if (!v) return;
    const lines = patterns[String(v.what)] ?? patterns.files;
    const file = await run("Ignore files", () => api.addToIgnore(id, lines, v.where === "local"));
    multi = new Set();
    refresh();
    if (file) notify("success", `Added ${lines.join(", ")} to ${v.where === "local" ? ".git/info/exclude" : ".gitignore"}`);
  };

  const items = (e: Entry): MenuItem[] => {
    const paths = targets(e);
    const list: MenuItem[] = [];
    const single = !multi.has(key(e)) || multi.size === 1;
    const gone = e.file.unstaged === "deleted" || (e.file.staged === "deleted" && !e.file.unstaged);
    const opening = single ? openItems(inRepo(repo.repo.root, e.file.relPath), gone && "Deleted in the working tree") : [];
    if (e.group === "ignored") return opening;
    if (e.group === "submodules") {
      const sub = submoduleAt.get(e.file.relPath);
      const missing = !sub?.current && "Not initialized";
      const absolute = inRepo(repo.repo.root, e.file.relPath);
      if (e.file.staged) list.push({ label: "Unstage", icon: MinusIcon, run: () => unstage([e.file.relPath]) });
      else
        list.push({
          label: "Stage Pointer Update",
          icon: PlusIcon,
          disabled: !recordable(e.file) && "Only changed inside",
          run: () => stage([e.file.relPath]),
        });
      list.push("separator", { label: "Open in New Tab", icon: OpenTabIcon, disabled: missing, run: () => tabs.open(absolute, "new") });
      return [...list, ...openItems(absolute, missing)];
    }
    if (e.group === "conflicts") {
      if (single) list.push({ label: "Resolve…", icon: MergeIcon, run: () => show(MergeDialog, (close) => ({ path: e.file.relPath, onClose: () => close() })).then(refresh) });
      list.push(
        { label: `Accept Yours (${sides.yours})`, icon: ArrowLeftIcon, run: () => acceptSide(paths, "ours") },
        { label: `Accept Theirs (${sides.theirs})`, icon: ArrowRightIcon, run: () => acceptSide(paths, "theirs") },
        "separator",
      );
    }
    if (e.group === "staged") list.push({ label: "Unstage", icon: MinusIcon, run: () => unstage(paths) });
    else list.push({ label: "Stage", icon: PlusIcon, run: () => stage(paths) });
    list.push({ label: "Rollback…", icon: RollbackIcon, run: () => discard(paths), danger: true }, "separator");
    list.push({ label: "Stash…", icon: StashIcon, run: () => stash(paths, multi.has(key(e)) ? [...multi].some((k) => k.startsWith("untracked:")) : e.group === "untracked") });
    list.push({ label: "Create patch…", icon: PatchIcon, run: () => createPatch(paths) });
    const untracked = multi.has(key(e)) ? [...multi].every((k) => k.startsWith("untracked:")) : e.group === "untracked";
    if (untracked) list.push({ label: "Ignore…", icon: IgnoreIcon, run: () => ignore(paths) });
    const exts = new Set(paths.map((p) => (p.endsWith("/") ? "" : (/\.([^./]+)$/.exec(p)?.[1] ?? ""))));
    const ext = exts.size === 1 ? [...exts][0] : "";
    if (untracked && ext) list.push({ label: `Track *.${ext} with LFS`, icon: LfsIcon, run: () => flows.lfsTrack([`*.${ext}`]) });
    list.push("separator");
    list.push({
      label: "Show history and annotations",
      icon: HistoryIcon,
      run: () => show(FileViewer, (close) => ({ path: e.file.relPath, onClose: () => close() })),
    });
    if (opening.length) list.push("separator", ...opening);
    return list;
  };

  const source: DiffSource | null = $derived.by(() => {
    if (!selected) return null;
    const path = selected.path;
    const entry = groups[selected.group].find((e) => e.file.relPath === path);
    if (!entry) return null;
    const oldPath = entry.file.renamedFrom ?? entry.file.relPath;
    switch (entry.group) {
      case "staged":
      case "unstaged":
        return { kind: "local", path: entry.file.relPath, oldPath };
      case "untracked":
        return { kind: "untracked", path: entry.file.relPath };
      case "ignored":
        // Ignored folders are listed as a whole.
        return entry.file.relPath.endsWith("/") ? null : { kind: "untracked", path: entry.file.relPath };
      case "conflicts":
        return { kind: "conflict", path: entry.file.relPath };
      case "submodules":
        return null;
    }
  });

  const diffSelection: DiffSelection | undefined = $derived.by(() => {
    if (source?.kind !== "local") return undefined;
    const path = source.path;
    return { included: included.has(path), stored: selections.get(path), onChange: (s: FileSelection) => pickChanges(path, s) };
  });

  const order = ORDER;
  const neighbour = (step: 1 | -1): Group | undefined => {
    if (!selected) return undefined;
    const filled = order.filter((g) => groups[g].length > 0);
    return filled[filled.indexOf(selected.group) + step];
  };
  const openGroup = (group: Group | undefined, last: boolean) => {
    if (!group) return;
    const entries = groups[group];
    if (collapsed.has(group)) collapsed = new Set([...collapsed].filter((g) => g !== group));
    multi = new Set();
    selected = { group, path: entries[last ? entries.length - 1 : 0].file.relPath };
  };

  const fileNav: FileNav | undefined = $derived.by(() => {
    if (!selected) return undefined;
    const current = selected;
    const nextGroup = neighbour(1);
    const previousGroup = neighbour(-1);
    return {
      label: GROUP_LABEL[current.group],
      files: groups[current.group].map((e) => ({ path: e.file.relPath, kind: e.kind })),
      index: groups[current.group].findIndex((e) => e.file.relPath === current.path),
      onSelect: (i: number) => {
        const entry = groups[current.group][i];
        if (!entry) return;
        multi = new Set();
        selected = { group: current.group, path: entry.file.relPath };
      },
      nextSet: nextGroup && (() => openGroup(nextGroup, false)),
      previousSet: previousGroup && (() => openGroup(previousGroup, true)),
    };
  });

  const toggleGroup = (group: Group) => {
    const next = new Set(collapsed);
    if (next.has(group)) next.delete(group);
    else next.add(group);
    collapsed = next;
  };

  /** Where a Shift+click range starts. */
  let anchor: string | null = null;

  /** The keys of the shown rows in order, from the list that holds both `row` and the row of `other`. */
  const rowKeys = (row: HTMLElement, other: string): string[] => {
    const selector = `li.file-row[data-key="${CSS.escape(other)}"]`;
    let root: HTMLElement | null = row;
    while (root && !root.querySelector(selector)) root = root.parentElement;
    return root ? [...root.querySelectorAll<HTMLElement>("li.file-row[data-key]")].map((r) => r.dataset.key!) : [];
  };

  // Ctrl+click adds or removes a row, Shift+click picks every row from the last one clicked.
  const clickRow = (ev: MouseEvent, e: Entry) => {
    const k = key(e);
    const current = selected ? `${selected.group}:${selected.path}` : null;
    const from = anchor ?? current;
    if (ev.shiftKey && from) {
      const keys = rowKeys(ev.currentTarget as HTMLElement, from);
      const a = keys.indexOf(from);
      const b = keys.indexOf(k);
      if (a >= 0 && b >= 0) {
        multi = new Set(keys.slice(Math.min(a, b), Math.max(a, b) + 1));
        selected = { group: e.group, path: e.file.relPath };
        return;
      }
    }
    anchor = k;
    if (ev.ctrlKey || ev.metaKey) {
      const next = new Set(multi.size ? multi : current ? [current] : []);
      if (next.has(k)) next.delete(k);
      else next.add(k);
      multi = next;
      if (next.has(k)) selected = { group: e.group, path: e.file.relPath };
    } else {
      multi = new Set();
      selected = { group: e.group, path: e.file.relPath };
    }
  };

  const rowMenu = (ev: MouseEvent, e: Entry) => {
    // A right click outside the picked rows works on that row alone.
    if (!multi.has(key(e))) {
      multi = new Set();
      selected = { group: e.group, path: e.file.relPath };
      anchor = key(e);
    }
    const list = items(e);
    if (list.length) contextMenu.open(ev, list);
  };

  const toggleDir = (k: string) => {
    const next = new Set(collapsedDirs);
    if (next.has(k)) next.delete(k);
    else next.add(k);
    collapsedDirs = next;
  };

  const byDir = (entries: Entry[]) => {
    const map = new Map<string, Entry[]>();
    for (const e of entries) {
      const dir = dirName(e.file.relPath.replace(/\/$/, ""));
      const list = map.get(dir);
      if (list) list.push(e);
      else map.set(dir, [e]);
    }
    return [...map].sort(([a], [b]) => (a === "" ? 1 : b === "" ? -1 : a.localeCompare(b)));
  };

  /** Every collapsible node key, for Collapse All. */
  const bucketKeys = (group: Group): string[] => {
    const dirs = (prefix: string, entries: Entry[]) => (byDirectory.value ? byDir(entries).filter(([dir]) => dir).map(([dir]) => `${prefix}/${dir}`) : []);
    if (!byFileType.value) return dirs(group, groups[group]);
    return byType(groups[group]).flatMap(([type, items]) => [`${group}#${type}`, ...dirs(`${group}#${type}`, items)]);
  };

  // Toolbar actions work on the selected rows, like the IDE's.
  const entryAt = $derived(new Map(ORDER.flatMap((g) => groups[g].map((e) => [key(e), e] as const))));
  const selectedEntries = $derived.by((): Entry[] => {
    const keys = multi.size ? [...multi] : selected ? [`${selected.group}:${selected.path}`] : [];
    return keys.flatMap((k) => {
      const entry = entryAt.get(k);
      return entry ? [entry] : [];
    });
  });
  const unique = (paths: string[]) => [...new Set(paths)];
  const rollbackPaths = $derived(unique(selectedEntries.filter((e) => e.group !== "ignored" && e.group !== "submodules").map((e) => e.file.relPath)));
  const stashEntries = $derived(selectedEntries.filter((e) => e.group === "staged" || e.group === "unstaged" || e.group === "untracked"));
  const stashPaths = $derived(unique(stashEntries.map((e) => e.file.relPath)));
  /** The files picked with Ctrl or Shift, else every changed file; one file goes through its menu. */
  const patchPaths = $derived(
    multi.size ? rollbackPaths : unique(repo.status.filter((s) => s.unstaged !== "ignored").map((s) => s.relPath)),
  );

  usePalette(() => {
    const changed = unique(repo.status.filter((s) => s.unstaged !== "ignored").map((s) => s.relPath));
    const none = !changed.length && "No local changes";
    return [
      { label: "Apply patch…", group: "Changes", icon: ApplyPatchIcon, run: applyPatch },
      { label: "Create patch of all changes…", group: "Changes", icon: PatchIcon, disabled: none, run: () => createPatch(changed) },
      { label: "Stash all changes…", group: "Changes", icon: StashIcon, disabled: none, run: () => stash(changed, true) },
    ];
  });

  const stashSilently = async () => {
    if (!stashPaths.length) return;
    const paths = stashPaths;
    const untracked = stashEntries.some((e) => e.group === "untracked");
    await act(`Stash ${paths.length} file(s)`, () => api.stashPush(id, null, untracked, false, paths));
    notify("success", `Stashed ${paths.length} file${paths.length === 1 ? "" : "s"}`);
  };
  const expandAll = () => {
    collapsed = new Set();
    collapsedDirs = new Set();
  };
  const collapseAll = () => {
    collapsed = new Set(order.filter((g) => groups[g].length > 0));
    collapsedDirs = new Set(order.flatMap(bucketKeys));
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const ctrl = e.ctrlKey || e.metaKey;
    const k = e.key.toLowerCase();
    if (ctrl && e.altKey && k === "p") byDirectory.value = !byDirectory.value;
    else if (ctrl && e.shiftKey && k === "h") stashSilently();
    else if (ctrl && !e.shiftKey && !e.altKey && k === "d" && source) diffWindow = true;
    else if (ctrl && e.altKey && k === "z" && rollbackPaths.length) discard(rollbackPaths);
    else return;
    e.preventDefault();
  };
</script>

{#snippet triCheckbox(checked: boolean, mixed: boolean, onChange: (on: boolean) => void, disabled: string | false = false, title = "Include in commit")}
  <input
    type="checkbox"
    class="include"
    title={disabled || title}
    disabled={!!disabled}
    {checked}
    indeterminate={mixed}
    onclick={(e) => e.stopPropagation()}
    onchange={(e) => onChange(e.currentTarget.checked)}
  />
{/snippet}

{#snippet groupHeader(group: Group)}
  {@const entries = groups[group]}
  {@const paths = entries.filter((e) => recordable(e.file)).map((e) => e.file.relPath)}
  {@const count = paths.filter((p) => included.has(p)).length}
  {@const partly = paths.some((p) => fileState(p) === "some")}
  <div class="group-header">
    <button class="tree-chevron" aria-label={collapsed.has(group) ? "Expand" : "Collapse"} onclick={() => toggleGroup(group)}>
      <Icon of={collapsed.has(group) ? ChevronRight : ChevronDown} />
    </button>
    {#if checkable(group)}
      {@render triCheckbox(
        count === paths.length && count > 0 && !partly,
        count > 0 && (count < paths.length || partly),
        (on) => setInclusion(paths, on),
        !paths.length && "Nothing to record: only changed inside",
      )}
    {/if}
    <span>
      {GROUP_LABEL[group]}
      <span class="muted">{entries.length} {group === "submodules" ? "submodule" : "file"}{entries.length === 1 ? "" : "s"}</span>
      {#if group === "submodules"}<span class="muted small-text">· commits only update the pointer</span>{/if}
    </span>
    <span class="spacer"></span>
    {#if group === "conflicts"}
      {@const all = entries.map((e) => e.file.relPath)}
      <button class="small" title="Keep the version of {sides.yours} in every conflicted file" onclick={() => acceptSide(all, "ours")}>All Yours</button>
      <button class="small" title="Keep the version of {sides.theirs} in every conflicted file" onclick={() => acceptSide(all, "theirs")}>All Theirs</button>
    {:else if group === "staged"}
      <button class="small" onclick={() => unstage(paths)}>Unstage all</button>
    {:else if checkable(group) && group !== "submodules"}
      <button class="small" onclick={() => stage(paths)}>Stage all</button>
    {/if}
  </div>
{/snippet}

<!-- How many conflict blocks are left; none left means the file only needs staging. -->
{#snippet conflictState(file: FileStatus)}
  {@const open = repo.conflictMarkers[file.relPath]}
  {#if open != null}
    <span class="spacer"></span>
    {#if open > 0}
      <span class="row-chip conflict" title="Conflict blocks still marked with <<<<<<< in the file">{open} conflict{open === 1 ? "" : "s"}</span>
    {:else}
      <span class="row-chip done" title="No conflict markers left: stage the file to mark it resolved">no markers left</span>
    {/if}
  {/if}
{/snippet}

<!-- Where the pointer would move, and what changed inside, as chips at the end of the row. -->
{#snippet submoduleState(file: FileStatus)}
  {@const sub = submoduleAt.get(file.relPath)}
  <span class="spacer"></span>
  {#if sub && !sub.current}
    <span class="row-chip">not initialized</span>
  {:else if sub}
    {#if sub.changes}
      <span class="row-chip" title="Files changed inside {file.relPath}: commit them in the submodule">
        {sub.changes} changed inside
      </span>
    {/if}
    {#if recordable(file)}
      <span class="row-chip pointer" title="A commit here moves the pointer of {file.relPath} to this commit">
        <Icon of={CommitIcon} size={12} />{pointerTo(file)}
      </span>
    {/if}
  {/if}
{/snippet}

{#snippet row(e: Entry, showDir: boolean)}
  {@const k = key(e)}
  <!-- Ignored folders come as one entry ending in a slash. -->
  {@const folder = e.file.relPath.endsWith("/")}
  {@const path = folder ? e.file.relPath.slice(0, -1) : e.file.relPath}
  {@const isSelected = multi.size ? multi.has(k) : selected?.group === e.group && selected.path === e.file.relPath}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <li
    class="file-row{isSelected ? ' selected' : ''}"
    data-key={k}
    onmousedown={(ev) => ev.shiftKey && ev.preventDefault()}
    onclick={(ev) => clickRow(ev, e)}
    oncontextmenu={(ev) => rowMenu(ev, e)}
  >
    {#if checkable(e.group)}
      {@render triCheckbox(
        fileState(e.file.relPath) === "all",
        fileState(e.file.relPath) === "some",
        (on) => setInclusion([e.file.relPath], on),
        !recordable(e.file) && "Only changed inside: commit those in the submodule",
        e.group === "submodules" ? `Point ${path} to ${pointerTo(e.file)} in this commit` : undefined,
      )}
    {:else}
      <span class="include"></span>
    {/if}
    {#if e.group === "submodules"}<Icon of={SubmoduleIcon} />{:else if folder}<FolderIcon />{:else}<FileIcon path={e.file.relPath} />{/if}
    <span class="file-name kind-{e.kind}">{baseName(path)}</span>
    {#if showDir}<span class="ellipsis file-dir">{dirName(path)}</span>{/if}
    {#if e.file.renamedFrom}<span class="muted small-text">← {e.file.renamedFrom}</span>{/if}
    {#if e.group === "submodules"}{@render submoduleState(e.file)}{/if}
    {#if e.group === "conflicts"}{@render conflictState(e.file)}{/if}
  </li>
{/snippet}

<!-- A collapsible node over some entries: a folder (`type` false) or a file type. -->
{#snippet bucket(group: Group, k: string, label: string, items: Entry[], type: boolean)}
  {@const isOpen = !collapsedDirs.has(k)}
  {@const paths = items.map((e) => e.file.relPath)}
  {@const states = paths.map(fileState)}
  <li>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="file-row dir-row" onclick={() => toggleDir(k)}>
      <span class="tree-chevron"><Icon of={isOpen ? ChevronDown : ChevronRight} /></span>
      {#if checkable(group)}
        {@render triCheckbox(
          states.every((x) => x === "all"),
          states.some((x) => x !== "none") && !states.every((x) => x === "all"),
          (on) => setInclusion(paths, on),
        )}
      {/if}
      {#if !type}
        <FolderIcon open={isOpen} />
      {:else if fileType(items[0].file.relPath) === "/"}
        <FolderIcon />
      {:else}
        <FileIcon path={items[0].file.relPath} />
      {/if}
      <span class="file-name">{label}</span>
      <span class="ellipsis file-dir">{items.length} file{items.length === 1 ? "" : "s"}</span>
    </div>
    {#if isOpen}
      <ul class="list tree-children">
        {#if type}
          {@render dirRows(group, k, items)}
        {:else}
          {#each items as e (key(e))}{@render row(e, false)}{/each}
        {/if}
      </ul>
    {/if}
  </li>
{/snippet}

{#snippet dirRows(group: Group, prefix: string, entries: Entry[])}
  {#if !byDirectory.value}
    {#each entries as e (key(e))}{@render row(e, true)}{/each}
  {:else}
    {#each byDir(entries) as [dir, items] (dir)}
      {#if dir}
        {@render bucket(group, `${prefix}/${dir}`, dir, items, false)}
      {:else}
        {#each items as e (key(e))}{@render row(e, false)}{/each}
      {/if}
    {/each}
  {/if}
{/snippet}

{#snippet entriesOf(group: Group)}
  {#if !byFileType.value}
    {@render dirRows(group, group, visible[group])}
  {:else}
    {#each byType(visible[group]) as [type, items] (type)}
      {@render bucket(group, `${group}#${type}`, type, items, true)}
    {/each}
  {/if}
{/snippet}

<Split id="changes.list" dir="row" initial={400} min={260}>
  {#snippet first()}
    <Split id="changes.commit" dir="column" initial={260} min={150} sizeSecond>
      {#snippet first()}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="pane changes-pane" tabindex="-1" onkeydown={onKeyDown}>
          <div class="bar">
            <RefreshButton onclick={refresh} busy={slowRead} title={slowRead ? "Reading the changes…" : "Refresh"} />
            <button class="icon" title="Rollback… (Ctrl+Alt+Z)" disabled={!rollbackPaths.length} onclick={() => discard(rollbackPaths)}>
              <Icon of={RollbackIcon} />
            </button>
            <button class="icon" title="Show Diff (Ctrl+D)" disabled={!source} onclick={() => (diffWindow = true)}>
              <Icon of={DiffIcon} />
            </button>
            <button class="icon" title="Stash Silently (Ctrl+Shift+H)" disabled={!stashPaths.length} onclick={stashSilently}>
              <Icon of={StashIcon} />
            </button>
            <button
              class="icon"
              title={patchPaths.length ? `Create Patch… (${multi.size ? `${patchPaths.length} selected files` : "all changes"})` : "Create Patch…\nNo changes"}
              disabled={!patchPaths.length}
              onclick={() => createPatch(patchPaths)}
            >
              <Icon of={PatchIcon} />
            </button>
            <button class="icon" title="Apply Patch…" onclick={applyPatch}>
              <Icon of={ApplyPatchIcon} />
            </button>
            <span class="view-options">
              <button class="icon with-arrow{viewMenu ? ' active' : ''}" title="View Options" onclick={() => (viewMenu = !viewMenu)}>
                <Icon of={EyeIcon} />
              </button>
              {#if viewMenu}
                <ViewMenu onClose={() => (viewMenu = false)}>
                  <MenuLabel>Group By</MenuLabel>
                  <MenuToggle checked={byDirectory.value} onClick={() => (byDirectory.value = !byDirectory.value)} shortcut="Ctrl+Alt+P">Directory</MenuToggle>
                  <MenuToggle checked={byFileType.value} onClick={() => (byFileType.value = !byFileType.value)}>File Type</MenuToggle>
                  <MenuLabel>Show</MenuLabel>
                  <MenuToggle checked={showIgnored.value} onClick={() => (showIgnored.value = !showIgnored.value)}>Ignored Files</MenuToggle>
                </ViewMenu>
              {/if}
            </span>
            <span class="bar-separator"></span>
            <button class="icon" title="Expand All" onclick={expandAll}>
              <Icon of={ExpandAllIcon} />
            </button>
            <button class="icon" title="Collapse All" onclick={collapseAll}>
              <Icon of={FoldIcon} />
            </button>
          </div>
          <div class="file-groups">
            {#if !repo.loaded}
              <div class="rows-loading"><span class="spinner"></span>Reading the changes…</div>
            {:else if repo.status.length === 0 && ignored.length === 0}
              <EmptyState icon={CheckIcon} title="No local changes" text="The working tree matches the last commit." />
            {:else if shown < rowCount}
              <div class="rows-loading">
                <span class="spinner small"></span>Listing files
                <progress max={rowCount} value={shown}></progress>
                <span class="muted small-text">{shown} / {rowCount}</span>
              </div>
            {/if}
            {#each order.filter((g) => groups[g].length > 0) as g (g)}
              <section>
                {@render groupHeader(g)}
                {#if !collapsed.has(g)}
                  <ul class="list tree-children">{@render entriesOf(g)}</ul>
                {/if}
              </section>
            {/each}
          </div>
        </div>
      {/snippet}
      {#snippet second()}
        {#key repo.info?.head ?? "HEAD"}
          <CommitBox
            include={repo.status.filter((f) => fileState(f.relPath) === "all").map((f) => f.path)}
            partial={repo.status.filter((f) => fileState(f.relPath) === "some").map((f) => partialCommit(f.path, selections.get(f.relPath)!))}
            exclude={repo.status.filter((f) => f.staged && !included.has(f.relPath)).map((f) => f.path)}
            onCommitted={(commit: string) => {
              selections = new Map();
              onCommitted(commit);
            }}
            onStash={stashChecked}
          />
        {/key}
      {/snippet}
    </Split>
  {/snippet}
  {#snippet second()}
    <section class="pane diff-pane">
      {#if selected?.group === "submodules"}
        <SubmoduleChange path={selected.path} />
      {:else if source}
        <FileDiff {source} selection={diffSelection} nav={fileNav} />
      {:else}
        <EmptyState icon={DiffIcon} title="Select a file to see its changes" />
      {/if}
      {#if diffWindow && source}
        <Modal title={source.path} wide="full" onClose={() => (diffWindow = false)}>
          <FileDiff {source} selection={diffSelection} nav={fileNav} />
        </Modal>
      {/if}
    </section>
  {/snippet}
</Split>
