import { getContext, setContext } from "svelte";
import { api, errorMessage, type BisectState, type BranchInfo, type Commit, type FetchReport, type FileStatus, type RepoInfo } from "./api";
import { app } from "./app.svelte";
import type { PaletteSource } from "./palette.svelte";

/** How often the shown repository reads its status. */
const POLL_MS = 4000;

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
  /** Replaced only when it changed: a large list costs a lot to show again. */
  status = $state.raw<FileStatus[]>([]);
  /** Whether the status was read once; until then an empty list says nothing. */
  loaded = $state(false);
  /** Whether a status read is running, for a spinner when it takes long. */
  loading = $state(false);
  #statusKey = "";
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
  /** Set to show the project settings, e.g. from a window tab's menu, or to go back from them to the view before. */
  projectSettingsRequest = $state<"show" | "hide" | null>(null);
  /** Whether the repository window shows its project settings. */
  projectSettingsShown = $state(false);

  /** Opens the project settings, or goes back to the view they were opened from. */
  toggleProjectSettings = () => (this.projectSettingsRequest = this.projectSettingsShown ? "hide" : "show");
  #loading = false;
  #again = false;
  /** When the status was last read, so a tab shown again knows whether it is due. */
  #readAt = 0;
  /** Who waits for the next read that started after their refresh. */
  #waiting: (() => void)[] = [];

  constructor(repo: RepoInfo) {
    this.repo = repo;
    this.id = repo.id;
  }

  /** Reloads everything; resolves when the status is read again. */
  refresh = () =>
    new Promise<void>((resolve) => {
      this.version++;
      this.#waiting.push(resolve);
      this.#load(true);
    });

  /** `again` reads once more after a running read, which may have started before a change. */
  async #load(again = false) {
    if (this.#loading) {
      this.#again ||= again;
      return;
    }
    this.#loading = true;
    this.loading = true;
    try {
      const [s, i, r] = await Promise.all([api.status(this.id), api.branchInfo(this.id), api.remotes(this.id).catch(() => null)]);
      const key = JSON.stringify(s);
      if (key !== this.#statusKey) {
        this.#statusKey = key;
        this.status = s;
      }
      this.loaded = true;
      this.#readAt = Date.now();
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
      this.loading = false;
      if (this.#again) {
        this.#again = false;
        this.#load();
      } else {
        for (const resolve of this.#waiting.splice(0)) resolve();
      }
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
    // A tab shown again catches up at once when the poll is due, its views included: they did
    // not reload while it was hidden.
    if (Date.now() - this.#readAt >= POLL_MS) this.refresh();
    const onFocus = () => this.refresh();
    window.addEventListener("focus", onFocus);
    // Not while an action runs: staging many files in parts would show every part on its own.
    const timer = setInterval(() => {
      if (document.hasFocus() && !app.busy) this.#load();
    }, POLL_MS);
    // Checked at once, so a tab shown again fetches right away when it is due, and once more
    // shortly after, since at the first start the settings may still be loading.
    const fetchCheck = () => this.#fetchDue() && this.#backgroundFetch();
    fetchCheck();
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
