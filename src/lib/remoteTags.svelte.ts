import { api, errorMessage, type RemoteTag } from "./api";

type Entry = {
  /** Tags per remote; a remote that could not be asked is missing. */
  byRemote: Record<string, RemoteTag[]>;
  /** Remote name → why it could not be asked. */
  errors: Record<string, string>;
  loading: boolean;
};

/** The tags on each remote, asked with `git ls-remote`; kept per repository until asked again. */
class RemoteTags {
  #repos = $state<Record<string, Entry>>({});

  of(id: string): Entry | undefined {
    return this.#repos[id];
  }

  async load(id: string) {
    const old = this.#repos[id];
    this.#repos[id] = { byRemote: old?.byRemote ?? {}, errors: old?.errors ?? {}, loading: true };
    const remotes = await api.remotes(id).catch(() => []);
    const byRemote: Record<string, RemoteTag[]> = {};
    const errors: Record<string, string> = {};
    await Promise.all(
      remotes.map(async (r) => {
        try {
          byRemote[r.name] = await api.remoteTags(id, r.name);
        } catch (e) {
          errors[r.name] = errorMessage(e);
        }
      }),
    );
    this.#repos[id] = { byRemote, errors, loading: false };
  }
}

export const remoteTags = new RemoteTags();
