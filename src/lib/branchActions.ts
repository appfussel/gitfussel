import CompareBranches from "../dialogs/CompareBranches.svelte";
import { api, type Branch, type BranchUpdate, type DeletedTag } from "./api";
import { app } from "./app.svelte";
import type { MenuItem } from "uifussel/lib/contextMenu.svelte";
import { dialogs } from "uifussel/lib/dialogs.svelte";
import { useFlows } from "./flows";
import { BranchIcon, CompareIcon, EditIcon, MergeIcon, NewBranchIcon, RebaseIcon, TrashIcon, UpdateIcon } from "./icons";
import { remoteTags } from "./remoteTags.svelte";
import { useRepo } from "./repo.svelte";

/** The actions offered for a branch or tag, in the branch popup and the log's branch tree. */
export function useBranchActions() {
  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const { form, confirm, show } = dialogs;
  const flows = useFlows();

  const deleteBranch = async (b: Branch) => {
    if (!b.remote) return flows.deleteBranch(b.name);
    if (await confirm("Delete remote branch", `Delete ${b.name} on the remote?`, "Delete", true)) {
      await run(`Delete remote branch ${b.name}`, () => api.deleteRemoteBranch(id, b.name));
      refresh();
    }
  };

  const tagsLabel = (names: string[]) => (names.length === 1 ? `tag ${names[0]}` : `${names.length} tags`);

  /** Deletes tags locally; the toast can restore them or delete them on the remotes too. */
  const deleteTags = async (names: string[]) => {
    if (names.length === 0) return;
    const deleted = await run(`Delete ${tagsLabel(names)}`, async () => {
      const done: DeletedTag[] = [];
      for (const name of names) done.push(await api.deleteTag(id, name));
      return done;
    });
    refresh();
    if (!deleted?.length) return;
    const label = tagsLabel(deleted.map((d) => d.name));
    const remotes = await api.remotes(id).catch(() => []);
    notify("info", `Deleted ${label}`, [
      {
        label: "Restore",
        run: async () => {
          await run(`Restore ${label}`, async () => {
            for (const d of deleted) await api.createTag(id, d.name, d.target, null);
          });
          refresh();
        },
      },
      ...(remotes.length
        ? [
            {
              label: remotes.length === 1 ? "Delete on Remote" : "Delete on Remotes",
              run: async () => {
                const ok = await run(`Delete ${label} on ${remotes.length === 1 ? remotes[0].name : "the remotes"}`, async () => {
                  for (const d of deleted) {
                    await api.deleteTagOnRemotes(id, d);
                    remoteTags.deleted(id, d);
                  }
                  return true;
                });
                // A failed delete may have reached some remotes.
                if (!ok) remoteTags.load(id);
                if (ok) notify("success", `Deleted ${label} on ${remotes.length === 1 ? remotes[0].name : "the remotes"}`);
              },
            },
          ]
        : []),
    ]);
  };

  /** Update Selected: fast-forwards local branches to their upstreams and reports each one. */
  const updateBranches = async (names: string[]) => {
    if (names.length === 0) return;
    const updates = await run(names.length === 1 ? `Update ${names[0]}` : `Update ${names.length} branches`, () => api.updateBranches(id, names));
    refresh();
    if (!updates) return;
    const text = (u: BranchUpdate) => {
      switch (u.status) {
        case "updated":
          return `${u.branch}: updated`;
        case "upToDate":
          return `${u.branch}: already up to date`;
        case "notFastForward":
          return `${u.branch}: diverged from its upstream, not updated`;
        case "noUpstream":
          return `${u.branch}: no tracked branch`;
        default:
          return `${u.branch}: ${u.message ?? "failed"}`;
      }
    };
    const failed = updates.some((u) => u.status === "failed" || u.status === "notFastForward");
    notify(failed ? "error" : "success", updates.map(text).join("\n"));
  };

  const compareWithCurrent = (name: string) => show(CompareBranches, (close) => ({ branch: name, onClose: () => close() }));

  const branchActions = (b: Branch): MenuItem[] => {
    const current = repo.info?.head ?? "HEAD";
    const items: MenuItem[] = [
      { label: "Checkout", icon: BranchIcon, run: () => flows.checkout(b.name), disabled: b.current && "Current branch" },
      { label: `New Branch from '${b.name}'…`, icon: NewBranchIcon, run: () => flows.newBranch(b.name) },
      "separator",
      { label: `Merge '${b.name}' into '${current}'`, icon: MergeIcon, run: () => flows.merge(b.name), disabled: b.current && "Current branch" },
      { label: `Rebase '${current}' onto '${b.name}'`, icon: RebaseIcon, run: () => flows.rebaseOnto(b.name), disabled: b.current && "Current branch" },
      "separator",
      { label: `Compare with '${current}'`, icon: CompareIcon, run: () => compareWithCurrent(b.name), disabled: b.current && "Current branch" },
    ];
    if (!b.remote) items.push({ label: "Update", icon: UpdateIcon, run: () => updateBranches([b.name]), disabled: !b.upstream && "No upstream" });
    items.push("separator");
    if (!b.remote) {
      items.push({
        label: "Rename…",
        icon: EditIcon,
        run: async () => {
          const v = await form({ title: `Rename ${b.name}`, fields: [{ name: "name", label: "New name", value: b.name }], confirm: "Rename" });
          if (v && v.name && v.name !== b.name) {
            await run(`Rename ${b.name}`, () => api.renameBranch(id, b.name, String(v.name).trim()));
            refresh();
          }
        },
      });
    }
    items.push({ label: "Delete", icon: TrashIcon, danger: true, disabled: b.current && "Current branch", run: () => deleteBranch(b) });
    return items;
  };

  const tagActions = (tag: string): MenuItem[] => {
    const current = repo.info?.head ?? "HEAD";
    return [
      { label: "Checkout", icon: BranchIcon, run: () => flows.checkout(tag) },
      { label: `New Branch from '${tag}'…`, icon: NewBranchIcon, run: () => flows.newBranch(tag) },
      "separator",
      { label: `Merge '${tag}' into '${current}'`, icon: MergeIcon, run: () => flows.merge(tag) },
      { label: `Compare with '${current}'`, icon: CompareIcon, run: () => compareWithCurrent(tag) },
      "separator",
      {
        label: "Delete",
        icon: TrashIcon,
        danger: true,
        run: () => deleteTags([tag]),
      },
    ];
  };

  return { branchActions, tagActions, deleteBranch, deleteTags, updateBranches, compareWithCurrent };
}
