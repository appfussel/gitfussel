import { api, errorMessage, onAppEvent, type RepoStyle, type Settings } from "./api";

export type ToastAction = { label: string; run: () => void };

export type Toast = {
  id: number;
  kind: "info" | "error" | "success";
  text: string;
  actions: ToastAction[];
};

export type ConsoleLine = { id: number; time: number; kind: "action" | "output" | "git" | "error"; text: string };

export type RunOptions = { quiet?: (error: unknown) => boolean | Promise<boolean> };

let nextId = 1;

/** Settings, toasts, the console and the action in progress, shared by the whole window. */
class AppState {
  settings = $state<Settings>({});
  toasts = $state<Toast[]>([]);
  consoleLines = $state<ConsoleLine[]>([]);
  busy = $state<string | null>(null);

  /** Loads the settings and starts listening to backend output. */
  start() {
    api.getSettings().then((s) => (this.settings = s));
    onAppEvent((e) => {
      if (e.type === "output") this.log("output", e.line);
      else if (e.type === "gitCommand" && e.stderr.trim()) this.log(e.success ? "git" : "error", e.stderr.trim());
    });
  }

  log = (kind: ConsoleLine["kind"], text: string) => {
    this.consoleLines = [...this.consoleLines.slice(-1999), { id: nextId++, time: Date.now(), kind, text }];
  };

  clearConsole = () => {
    this.consoleLines = [];
  };

  dismiss = (id: number) => {
    this.toasts = this.toasts.filter((x) => x.id !== id);
  };

  notify = (kind: Toast["kind"], text: string, action?: ToastAction | ToastAction[]) => {
    if (kind === "error") api.logError(text).catch(() => {});
    const id = nextId++;
    const actions = action ? [action].flat() : [];
    this.toasts = [...this.toasts.slice(-4), { id, kind, text, actions }];
    setTimeout(() => this.dismiss(id), actions.length ? 12000 : kind === "error" ? 10000 : 5000);
  };

  /**
   * Runs a user action: shows it as busy, logs it and reports errors. Resolves to undefined on
   * failure. `quiet` decides whether a failure is expected and needs no toast (a stop on conflicts).
   */
  run = async <T>(label: string, action: () => Promise<T>, options?: RunOptions): Promise<T | undefined> => {
    this.busy = label;
    this.log("action", label);
    try {
      return await action();
    } catch (e) {
      const message = errorMessage(e);
      this.log("error", message);
      if (options?.quiet && (await Promise.resolve(options.quiet(e)).catch(() => false))) return undefined;
      this.notify("error", `${label} failed: ${message}`);
      return undefined;
    } finally {
      this.busy = null;
    }
  };

  saveSettings = async (s: Settings) => {
    await api.saveSettings(s);
    this.settings = s;
  };

  /** Changes the settings as the backend has them now; it changes some itself (trust, recent repositories). */
  updateSettings = async (change: (s: Settings) => Settings) => this.saveSettings(change(await api.getSettings()));

  /** Branches protected in the repository at `root`: the global ones it does not lift, and its own. */
  protectedIn = (root: string): string[] => {
    const own = this.settings.projectProtection?.[root];
    const lifted = own?.lifted ?? [];
    return [...(this.settings.protectedBranches ?? []).filter((b) => !lifted.includes(b)), ...(own?.added ?? [])];
  };

  /** The look of the repository at `root`, if it has one. */
  styleOf = (root: string): RepoStyle | undefined => this.settings.repoStyles?.[root];

  setStyle = (root: string, style: RepoStyle) =>
    this.updateSettings((s) => {
      const { [root]: _, ...rest } = s.repoStyles ?? {};
      const empty = !style.image && !style.background && !style.color;
      return { ...s, repoStyles: empty ? rest : { ...rest, [root]: style } };
    });
}

export const app = new AppState();
