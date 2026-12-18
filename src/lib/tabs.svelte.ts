import { api, type RepoInfo } from "./api";
import { app } from "./app.svelte";
import { RepoState, setActiveRepo } from "./repo.svelte";

/** A window tab: the start screen, a repository waiting for trust, or an open repository. */
export class RepoTab {
  readonly key = nextKey++;
  repo = $state<RepoInfo | null>(null);
  state = $state<RepoState | null>(null);
  /** Shown as its icon only, in front of the other tabs. */
  iconOnly = $state(false);
}

let nextKey = 1;

const OPEN_KEY = "tabs.open";
const ACTIVE_KEY = "tabs.active";
const ICON_ONLY_KEY = "tabs.iconOnly";

class Tabs {
  list = $state<RepoTab[]>([new RepoTab()]);
  active = $state<RepoTab>(this.list[0]);
  /** A page over all tabs, the settings or the info; picking a tab hides it again. */
  page = $state<"settings" | "info" | null>(null);

  get settings() {
    return this.page === "settings";
  }
  set settings(shown: boolean) {
    if (shown) this.page = "settings";
    else if (this.page === "settings") this.page = null;
  }

  get info() {
    return this.page === "info";
  }
  set info(shown: boolean) {
    if (shown) this.page = "info";
    else if (this.page === "info") this.page = null;
  }

  /** Opens the repositories of the last session again, in their tabs. */
  async restore() {
    let paths: string[] = [];
    let index = 0;
    let iconOnly: string[] = [];
    try {
      paths = JSON.parse(localStorage.getItem(OPEN_KEY) ?? "[]");
      index = Number(localStorage.getItem(ACTIVE_KEY) ?? 0);
      iconOnly = JSON.parse(localStorage.getItem(ICON_ONLY_KEY) ?? "[]");
    } catch {
      // Start with an empty tab.
    }
    if (paths.length === 0) return;
    const infos = await Promise.all(paths.map((p) => api.openRepo(p).catch(() => null)));
    const opened = infos.filter((i): i is RepoInfo => !!i);
    if (opened.length === 0) return;
    const restored = opened.map((info) => this.#tabFor(info));
    for (const tab of restored) tab.iconOnly = iconOnly.includes(tab.repo!.root);
    this.list = restored;
    this.active = restored[Math.min(Math.max(index, 0), restored.length - 1)];
    this.#activated();
  }

  /** Shows the repository at `path`: its tab when it is open already, else in `tab` (the shown one by default), replacing what it showed. */
  async open(path: string, tab: RepoTab | "new" = this.active) {
    const info = await app.run("Open repository", () => api.openRepo(path));
    if (info) this.opened(info, tab);
  }

  /** Puts a repository the backend just opened, created or cloned into a tab. */
  async opened(info: RepoInfo | undefined, tab: RepoTab | "new" = this.active) {
    if (!info) return;
    const existing = this.list.find((t) => t.repo?.id === info.id);
    if (existing) {
      // An empty tab that only led here is not needed any more.
      if (tab !== "new" && tab !== existing && !tab.repo) this.list = this.list.filter((t) => t !== tab);
      this.select(existing);
    } else if (tab === "new") {
      const created = this.#tabFor(info);
      const at = Math.max(this.list.indexOf(this.active) + 1, this.#iconOnlyCount());
      this.list = [...this.list.slice(0, at), created, ...this.list.slice(at)];
      this.select(created);
    } else {
      if (tab.repo && !this.list.some((t) => t !== tab && t.repo?.id === tab.repo!.id)) api.closeRepo(tab.repo.id);
      this.#fill(tab, info);
      this.#activated();
    }
    // Recent repositories changed in the backend.
    await app.saveSettings(await api.getSettings());
  }

  trust(tab: RepoTab) {
    if (!tab.repo) return;
    this.#fill(tab, { ...tab.repo, trusted: true });
    this.#activated();
  }

  /** Shows the trust question again in every tab of the repository. */
  untrust(root: string) {
    for (const tab of this.list) if (tab.repo?.root === root) this.#fill(tab, { ...tab.repo, trusted: false });
    this.#activated();
  }

  /** A new tab with the start screen. */
  add() {
    const tab = new RepoTab();
    this.list = [...this.list, tab];
    this.select(tab);
  }

  close(tab: RepoTab) {
    if (tab.repo && !this.list.some((t) => t !== tab && t.repo?.id === tab.repo!.id)) api.closeRepo(tab.repo.id);
    const index = this.list.indexOf(tab);
    const rest = this.list.filter((t) => t !== tab);
    if (rest.length === 0) rest.push(new RepoTab());
    this.list = rest;
    if (this.active === tab) this.active = rest[Math.min(index, rest.length - 1)];
    this.#activated();
  }

  select(tab: RepoTab) {
    this.page = null;
    this.active = tab;
    this.#activated();
  }

  /** Puts `tab` at index `to`; tabs shown as icon only stay in front of the others. */
  move(tab: RepoTab, to: number) {
    const rest = this.list.filter((t) => t !== tab);
    const front = rest.filter((t) => t.iconOnly).length;
    const at = tab.iconOnly ? Math.min(to, front) : Math.max(to, front);
    this.list = [...rest.slice(0, at), tab, ...rest.slice(at)];
    this.#changed();
  }

  /** Shows `tab` as its icon only, last of the icon tabs, or with its name again, first of the others. */
  setIconOnly(tab: RepoTab, iconOnly: boolean) {
    tab.iconOnly = iconOnly;
    this.move(tab, this.#iconOnlyCount() - (iconOnly ? 1 : 0));
  }

  /** The tab `step` places to the right of the shown one, wrapping around. */
  cycle(step: number) {
    const n = this.list.length;
    this.select(this.list[(((this.list.indexOf(this.active) + step) % n) + n) % n]);
  }

  #tabFor(info: RepoInfo): RepoTab {
    const tab = new RepoTab();
    this.#fill(tab, info);
    // Loads once, so a tab in the background shows its branch.
    tab.state?.refresh();
    return tab;
  }

  #fill(tab: RepoTab, info: RepoInfo) {
    tab.repo = info;
    tab.state = info.trusted ? new RepoState(info) : null;
  }

  #iconOnlyCount() {
    return this.list.filter((t) => t.iconOnly).length;
  }

  #activated() {
    setActiveRepo(this.active.state);
    this.#changed();
  }

  #changed() {
    const open = this.list.filter((t) => t.repo?.trusted);
    localStorage.setItem(OPEN_KEY, JSON.stringify(open.map((t) => t.repo!.root)));
    localStorage.setItem(ACTIVE_KEY, String(Math.max(open.indexOf(this.active), 0)));
    localStorage.setItem(ICON_ONLY_KEY, JSON.stringify(open.filter((t) => t.iconOnly).map((t) => t.repo!.root)));
  }
}

export const tabs = new Tabs();
