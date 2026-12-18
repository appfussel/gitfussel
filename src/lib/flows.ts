import { api, logQuery, shortId, type BisectMark, type CheckoutOptions, type Commit, type ResetMode } from "./api";
import { autosquash } from "./autosquash";
import { rememberBranch } from "./recentBranches";
import { app } from "./app.svelte";
import { dialogs } from "uifussel/lib/dialogs.svelte";
import { useRepo } from "./repo.svelte";

/** Multi-step git actions shared by several views; for components inside the repository window. */
export function useFlows() {
  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const { confirm, form } = dialogs;

  /**
   * Runs a merge, rebase, cherry-pick… A stop on conflicts is no failure: the conflicts dialog
   * opens by itself (see OperationBanner), so it gets no error toast.
   */
  const operate = async <T>(label: string, action: () => Promise<T>): Promise<T | undefined> => {
    const result = await run(label, action, {
      quiet: async () => (await api.status(id)).some((s) => s.unstaged === "conflicted"),
    });
    refresh();
    return result;
  };

  const checkout = async (branch: string, options: CheckoutOptions = {}): Promise<void> => {
    const outcome = await run(`Checkout ${branch}`, () => api.checkout(id, branch, options));
    refresh();
    if (!outcome) return;
    if (outcome.kind === "done" || outcome.kind === "conflicts" || outcome.kind === "restoreFailed") rememberBranch(id, branch);
    switch (outcome.kind) {
      case "done":
        notify("success", `Checked out ${branch}`);
        return;
      case "localChanges": {
        const values = await form({
          title: "Local changes would be overwritten",
          text: `${outcome.files.length} file(s) would be overwritten by checking out ${branch}:\n${outcome.files.slice(0, 10).join("\n")}`,
          fields: [
            {
              name: "mode",
              label: "How to continue",
              type: "select",
              value: "smart",
              options: [
                { value: "smart", label: "Smart checkout (save and restore the changes)" },
                { value: "force", label: "Force checkout (discard the changes)" },
              ],
            },
          ],
          confirm: "Checkout",
        });
        if (values) await checkout(branch, { ...options, mode: values.mode as "smart" | "force" });
        return;
      }
      case "untrackedFiles":
        notify(
          "error",
          `Untracked files would be ${outcome.removed ? "removed" : "overwritten"} by the checkout: ${outcome.files.slice(0, 5).join(", ")}`,
        );
        return;
      case "localBranchAhead": {
        const values = await form({
          title: "Local branch has other commits",
          text: `${outcome.local} has commits that ${outcome.remote} does not have.`,
          fields: [
            {
              name: "diverged",
              label: "How to continue",
              type: "select",
              value: "rebase",
              options: [
                { value: "rebase", label: `Rebase ${outcome.local} onto ${outcome.remote}` },
                { value: "reset", label: `Drop the local commits` },
              ],
            },
          ],
          confirm: "Checkout",
        });
        if (values) await checkout(branch, { ...options, diverged: values.diverged as "rebase" | "reset" });
        return;
      }
      case "conflicts":
        notify("error", `Checked out ${branch}, but restoring local changes left conflicts in ${outcome.files.length} file(s).`);
        return;
      case "restoreFailed":
        notify("error", `Checked out ${branch}, but local changes could not be restored: ${outcome.message}`);
        return;
      case "checkedOutInWorktree":
        notify("error", `${outcome.branch} is checked out in the worktree ${outcome.path}`);
        return;
    }
  };

  const merge = async (branch: string, smart = false): Promise<void> => {
    const outcome = await operate(`Merge ${branch}`, () => api.merge(id, branch, {}, smart));
    if (!outcome) return;
    switch (outcome.kind) {
      case "done":
      case "squashed":
      case "readyToCommit":
        notify("success", `Merged ${branch}`);
        return;
      case "alreadyUpToDate":
        notify("info", "Already up to date");
        return;
      case "conflicts":
        return;
      case "localChanges":
        if (await confirm("Local changes in the way", `The merge would overwrite ${outcome.files.length} changed file(s). Save them and restore them after the merge?`, "Smart merge")) {
          await merge(branch, true);
        }
        return;
    }
  };

  const rebaseOnto = async (upstream: string) => {
    await operate(`Rebase onto ${upstream}`, () => api.rebase(id, upstream, {}));
  };

  const newBranch = async (start?: string) => {
    const values = await form({
      title: start ? `New branch from ${start}` : "New branch",
      fields: [
        { name: "name", label: "Name" },
        { name: "checkout", label: "Checkout branch", type: "checkbox", value: true },
      ],
      confirm: "Create",
    });
    if (!values || !values.name) return;
    await run(`Create branch ${values.name}`, () => api.createBranch(id, String(values.name).trim(), start ?? null, Boolean(values.checkout)));
    refresh();
  };

  /** Asks how, then resets the current branch to `commit`; `label` names it in the dialog. */
  const reset = async (commit: string, label: string, mode: ResetMode = "mixed") => {
    const v = await form({
      title: `Reset ${repo.info?.head ?? "HEAD"} to ${label}`,
      fields: [
        {
          name: "mode",
          label: "Mode",
          type: "select",
          value: mode,
          options: [
            { value: "soft", label: "Soft: keep changes staged" },
            { value: "mixed", label: "Mixed: keep changes unstaged" },
            { value: "hard", label: "Hard: discard all changes" },
            { value: "keep", label: "Keep: reset, keep local changes" },
          ],
        },
      ],
      confirm: "Reset",
      danger: true,
    });
    if (!v) return;
    await run(`Reset to ${label}`, () => api.reset(id, commit, v.mode as ResetMode));
    refresh();
  };

  /** Folds the `fixup!`, `squash!` and `amend!` commits after `base` into the commits they name. */
  const applyFixups = async (base: string | null) => {
    const range = await run("Load commits", () => api.log(id, base ? logQuery({ range: `${base}..HEAD`, limit: 1000 }) : logQuery({ branch: "HEAD", limit: 1000 })));
    if (!range) return;
    if (range.some((c) => c.parents.length > 1)) {
      notify("error", "Cannot apply fixup commits across merge commits");
      return;
    }
    const full = (c: Commit) => (c.messageTruncated ? api.logDetails(id, c.id).then((d) => d.message) : Promise.resolve(c.message));
    const { entries, folded } = await autosquash([...range].reverse(), full);
    if (!folded) {
      notify("info", "No fixup commits to apply here");
      return;
    }
    const label = `Apply ${folded} fixup commit${folded === 1 ? "" : "s"}`;
    if ((await operate(label, () => api.interactiveRebase(id, base, entries).then(() => true))) === true) notify("success", `Applied ${folded} fixup commit${folded === 1 ? "" : "s"}`);
  };

  /** Marks a commit (HEAD without one) for the bisect, starting one when none runs. */
  const bisectMark = async (mark: BisectMark, commit: string | null = null) => {
    const what = mark === "skip" ? "Skip" : `Mark ${mark}`;
    await operate(`${what}${commit ? ` ${shortId(commit)}` : ""}`, () => api.bisectMark(id, mark, commit));
  };

  /** Bisects between a bad commit and older good ones. */
  const bisectStart = async (bad: string, good: string[]) => {
    await operate(`Bisect between ${shortId(bad)} and ${good.map(shortId).join(", ")}`, () => api.bisectStart(id, bad, good));
  };

  const bisectReset = async () => {
    if ((await operate("End bisect", () => api.bisectReset(id).then(() => true))) === true) notify("info", "Ended the bisect");
  };

  /** Hands files matching `patterns` to LFS in `.gitattributes`; without git-lfs only when the user agrees. */
  const lfsTrack = async (patterns: string[]) => {
    const overview = await api.lfsOverview(id).catch(() => null);
    if (
      overview &&
      !overview.installed &&
      !(await confirm("Git LFS is not installed", "Without git-lfs, Git stores matching files as they are, not in LFS. Add the patterns anyway?", "Add patterns"))
    )
      return;
    const what = patterns.join(", ");
    if ((await run(`Track ${what} with LFS`, () => api.lfsTrack(id, patterns).then(() => true))) === true) {
      notify("success", `${what} now go to LFS; commit .gitattributes along with the files`);
    }
    refresh();
  };

  const deleteBranch = async (name: string) => {
    const deleted = await run(`Delete branch ${name}`, () => api.deleteBranch(id, name));
    refresh();
    if (deleted) {
      notify("info", `Deleted branch ${name}${deleted.unmerged ? " (it was not fully merged)" : ""}`, {
        label: "Restore",
        run: async () => {
          await run(`Restore branch ${name}`, () => api.restoreBranch(id, deleted));
          refresh();
        },
      });
    }
  };

  const isProtected = (branch: string | null | undefined) =>
    !!branch && app.protectedIn(repo.repo.root).includes(branch.replace(/^[^/]+\//, ""));

  return {
    checkout,
    merge,
    rebaseOnto,
    newBranch,
    reset,
    applyFixups,
    bisectMark,
    bisectStart,
    bisectReset,
    lfsTrack,
    deleteBranch,
    isProtected,
    operate,
    get head() {
      return repo.info?.head ?? null;
    },
  };
}
