import { api, errorMessage, type DeletedTag, type RemoteTag } from "./api";

type Entry = {
  /** Tags per remote; a remote that was never reached is missing. */
  byRemote: Record<string, RemoteTag[]>;
  /** Remote name → why it could not be asked. */
  errors: Record<string, string>;
  loading: boolean;
  /** When the remotes were last asked, in ms. */
  checkedAt: number;
};

/** Older lists are shown, but asked again in the background. */
const MAX_AGE = 5 * 60 * 1000;

const storageKey = (id: string) => `remoteTags:${id}`;

/**
 * The tags on each remote, asked with `git ls-remote`. Kept per repository across restarts,
 * and updated in place when gitfussel itself pushes or deletes a tag.
 */
class RemoteTags {
  #repos = $state<Record<string, Entry>>({});

  of(id: string): Entry | undefined {
    return this.#repos[id];
  }

  /** Shows the stored list right away and asks the remotes only when it is missing or old. */
  open(id: string) {
    if (!this.#repos[id]) {
      try {
        const stored = JSON.parse(localStorage.getItem(storageKey(id)) ?? "null");
        if (stored?.byRemote) this.#repos[id] = { byRemote: stored.byRemote, errors: {}, loading: false, checkedAt: stored.checkedAt ?? 0 };
      } catch {
        localStorage.removeItem(storageKey(id));
      }
    }
    const entry = this.#repos[id];
    if (!entry || (!entry.loading && Date.now() - entry.checkedAt > MAX_AGE)) this.load(id);
  }

  async load(id: string) {
    const old = this.#repos[id];
    if (old?.loading) return;
    this.#repos[id] = { byRemote: old?.byRemote ?? {}, errors: old?.errors ?? {}, loading: true, checkedAt: old?.checkedAt ?? 0 };
    const remotes = await api.remotes(id).catch(() => []);
    const byRemote: Record<string, RemoteTag[]> = {};
    const errors: Record<string, string> = {};
    await Promise.all(
      remotes.map(async (r) => {
        try {
          byRemote[r.name] = await api.remoteTags(id, r.name);
        } catch (e) {
          errors[r.name] = errorMessage(e);
          // Keeps what was known; the error marks it as possibly out of date.
          const known = this.#repos[id]?.byRemote[r.name];
          if (known) byRemote[r.name] = known;
        }
      }),
    );
    this.#repos[id] = { byRemote, errors, loading: false, checkedAt: Date.now() };
    this.#save(id);
  }

  /** A tag just pushed to `remote`. */
  pushed(id: string, remote: string, tag: RemoteTag) {
    const entry = this.#repos[id];
    if (!entry) return;
    entry.byRemote[remote] = [...(entry.byRemote[remote] ?? []).filter((t) => t.name !== tag.name), tag];
    this.#save(id);
  }

  /** A tag just deleted on every remote where it pointed at `target`. */
  deleted(id: string, tag: DeletedTag) {
    const entry = this.#repos[id];
    if (!entry) return;
    for (const [remote, list] of Object.entries(entry.byRemote)) {
      entry.byRemote[remote] = list.filter((t) => t.name !== tag.name || t.target !== tag.target);
    }
    this.#save(id);
  }

  #save(id: string) {
    const entry = this.#repos[id];
    if (entry) localStorage.setItem(storageKey(id), JSON.stringify({ byRemote: entry.byRemote, checkedAt: entry.checkedAt }));
  }
}

export const remoteTags = new RemoteTags();
