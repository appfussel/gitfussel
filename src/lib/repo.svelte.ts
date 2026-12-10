import { getContext, setContext } from "svelte";
import { api, errorMessage, type BisectState, type BranchInfo, type Commit, type FetchReport, type FileStatus, type RepoInfo } from "./api";
import { app } from "./app.svelte";
import type { PaletteSource } from "./palette.svelte";

export type FetchState = {
  /** When the remotes were last fetched, by hand or in the background. */
  at: number | null;
  running: boolean;
  /** Why the last fetch failed for some remote. */
  error: string | null;
};

/** The open repository: its status and branch, reloaded on focus, every few seconds and after changes. */
export class RepoState {
  readonly repo: RepoInfo;
  readonly id: string;
  status = $state<FileStatus[]>([]);
  info = $state<BranchInfo | null>(null);
  /** Names of the remotes, so actions for several remotes show only when there are several. */
  remotes = $state<string[]>([]);
  /** Open conflict blocks per conflicted file; `null` when there is no text to count. */
  conflictMarkers = $state.raw<Record<string, number | null>>({});
  /** The running bisect, loaded while Git is bisecting. */
  bisect = $state.raw<BisectState | null>(null);
  /** Bumped after every change; views reload what they show when it changes. */
  version = $state(0);
  /** What the shortcuts do in this repository, set by the components that own the actions. */
  readonly commands = new Map<string, () => void>();
  /** What the views add to the command palette (see `usePalette`). */
  readonly paletteSources = new Set<PaletteSource>();
  /** A commit the log wants a fixup commit for; the commit box picks it up. */
  fixupFor = $state<Commit | null>(null);
  fetched = $state<FetchState>({ at: null, running: false, error: null });
  /** Set to show the project settings, e.g. from a window tab's menu. */
  showProjectSettings = $state(false);
  #loading = false;

  constructor(repo: RepoInfo) {
    this.repo = repo;
    this.id = repo.id;
  }

  refresh = () => {
    this.version++;
    this.#load();
  };

  async #load() {
    if (this.#loading) return;
    this.#loading = true;
    try {
      const [s, i, r] = await Promise.all([api.status(this.id), api.branchInfo(this.id), api.remotes(this.id).catch(() => null)]);
      this.status = s;
      this.info = i;
      const names = r?.map((x) => x.name) ?? this.remotes;
      if (names.join("\n") !== this.remotes.join("\n")) this.remotes = names;
      const conflicted = s.filter((f) => f.unstaged === "conflicted").map((f) => f.relPath);
      const counts = conflicted.length ? await api.conflictMarkers(this.id, conflicted).catch(() => null) : [];
      const markers = Object.fromEntries(conflicted.map((p, i) => [p, counts?.[i] ?? null]));
      if (JSON.stringify(markers) !== JSON.stringify(this.conflictMarkers)) this.conflictMarkers = markers;
      const bisect = i.operation === "bisect" ? await api.bisectState(this.id).catch(() => null) : null;
      if (JSON.stringify(bisect) !== JSON.stringify(this.bisect)) this.bisect = bisect;
    } catch {
      // The next refresh tries again.
    } finally {
      this.#loading = false;
    }
  }

  /** Remembers a fetch's time and the remotes that failed. */
  markFetched(report: FetchReport) {
    const failed = report.remotes.filter((r) => r.error);
    this.fetched = { at: Date.now(), running: false, error: failed.length ? failed.map((r) => `${r.remote}: ${r.error?.message}`).join("\n") : null };
  }

  /** Whether the background fetch is due: never fetched, or longer ago than the interval. */
  #fetchDue(): boolean {
    const minutes = app.settings.fetchIntervalMinutes ?? 0;
    if (minutes <= 0 || this.fetched.running || app.busy) return false;
    return this.fetched.at === null || Date.now() - this.fetched.at >= minutes * 60_000;
  }

  /** Fetches all remotes without prompting and tells when the current branch got new commits. */
  async #backgroundFetch() {
    this.fetched = { ...this.fetched, running: true };
    const before = this.info;
    try {
      this.markFetched(await api.backgroundFetch(this.id));
    } catch (e) {
      this.fetched = { at: Date.now(), running: false, error: errorMessage(e) };
      app.log("error", `Background fetch failed: ${errorMessage(e)}`);
      return;
    }
    this.refresh();
    const after = await api.branchInfo(this.id).catch(() => null);
    if (!after?.upstream || !before || before.head !== after.head || before.upstream !== after.upstream) return;
    const added = after.behind - before.behind;
    if (added <= 0) return;
    app.notify("info", `${added} new commit${added === 1 ? "" : "s"} on ${after.upstream}`, {
      label: "Pull…",
      run: () => this.commands.get("pull")?.(),
    });
  }

  /** Starts loading, polling and fetching in the background; returns the function that stops it. */
  start(): () => void {
    this.#load();
    const onFocus = () => this.refresh();
    window.addEventListener("focus", onFocus);
    const timer = setInterval(() => {
      if (document.hasFocus()) this.#load();
    }, 4000);
    // Checked often, so a repository shown again after a while fetches soon; the settings may still be loading at first.
    const fetchCheck = () => this.#fetchDue() && this.#backgroundFetch();
    const firstFetch = setTimeout(fetchCheck, 3000);
    const fetchTimer = setInterval(fetchCheck, 30_000);
    return () => {
      window.removeEventListener("focus", onFocus);
      clearInterval(timer);
      clearTimeout(firstFetch);
      clearInterval(fetchTimer);
    };
  }
}

const KEY = Symbol("repo");
let active: RepoState | null = null;

/** Gives the components below the calling one their repository; a window per open tab calls it. */
export function provideRepo(state: RepoState) {
  setContext(KEY, state);
}

/** The repository of the shown tab; dialogs are mounted outside the tabs and use it. */
export function setActiveRepo(state: RepoState | null) {
  active = state;
}

/** The repository of the calling component's tab; only during component init inside a repository window or its dialogs. */
export function useRepo(): RepoState {
  const state = getContext<RepoState | undefined>(KEY) ?? active;
  if (!state) throw new Error("useRepo without an open repository");
  return state;
}
