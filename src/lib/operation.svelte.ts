import { api, logQuery, type MergeSides } from "./api";
import { useRepo } from "./repo.svelte";

export type OperationState = {
  operation: string;
  sides: MergeSides | null;
  /** The commit being applied: its subject and, during a rebase, its place in the sequence. */
  commit: { id: string; summary: string; index?: number; total?: number } | null;
  /** `Rebasing feature onto main`, `Merging main into feature`… */
  title: string;
};

/**
 * What the merge, rebase, cherry-pick or revert in progress is doing; `current` is null when none is.
 * Call it while a component initializes.
 */
export function useOperation(): { readonly current: OperationState | null } {
  const repo = useRepo();
  let state = $state<OperationState | null>(null);

  $effect(() => {
    const id = repo.id;
    const operation = repo.info?.operation ?? null;
    const rebase = repo.info?.rebase ?? null;
    void repo.version;
    if (!operation) {
      state = null;
      return;
    }
    let alive = true;
    (async () => {
      const sides = await api.mergeSides(id).catch(() => null);
      let commit: OperationState["commit"] = null;
      if (sides?.commit) {
        if (operation === "rebase" && rebase) {
          // The commits being replayed, oldest first; the stopped one is REBASE_HEAD.
          const list = await api.log(id, { ...logQuery({ limit: 1000 }), range: `${rebase.onto}..${rebase.original.commit}`, order: "topo" }).catch(() => []);
          const replay = [...list].reverse();
          const index = replay.findIndex((c) => c.id.startsWith(sides.commit!));
          if (index >= 0) commit = { id: replay[index].shortId, summary: replay[index].summary, index: index + 1, total: replay.length };
        }
        if (!commit) {
          const details = await api.logDetails(id, sides.commit).catch(() => null);
          commit = { id: sides.commit, summary: details?.message.split("\n")[0] ?? "" };
        }
      }
      const branch = sides?.branch ?? rebase?.original.branch ?? "HEAD";
      const other = sides?.otherBranch ?? sides?.commit ?? "";
      const title =
        operation === "rebase"
          ? `Rebasing ${branch}${other ? ` onto ${other}` : ""}`
          : operation === "merge"
            ? `Merging ${other || "changes"} into ${branch}`
            : operation === "cherry-pick"
              ? `Cherry-picking into ${branch}`
              : operation === "revert"
                ? `Reverting in ${branch}`
                : `${operation} in progress`;
      if (alive) state = { operation, sides, commit, title };
    })();
    return () => {
      alive = false;
    };
  });

  return {
    get current() {
      return state;
    },
  };
}

/** `commit 2 of 3: “Subject”`, or the commit's id and subject outside a rebase. */
export function describeCommit(state: OperationState | null): string {
  const c = state?.commit;
  if (!c) return "";
  const where = c.index && c.total ? `commit ${c.index} of ${c.total}` : c.id;
  return c.summary ? `${where}: “${c.summary}”` : where;
}
