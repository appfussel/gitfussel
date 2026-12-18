import PullDialog from "../dialogs/PullDialog.svelte";
import PushRejectedDialog, { type PushRejection, type RejectedChoice } from "../dialogs/PushRejectedDialog.svelte";
import { api, shortId, type IdeError, type PushReport } from "./api";
import { app } from "./app.svelte";
import { dialogs } from "uifussel/lib/dialogs.svelte";
import { useFlows } from "./flows";
import { useRepo } from "./repo.svelte";

export type PushOptions = {
  /** The branch name on the remotes. */
  target: string;
  force: boolean;
  /** The remote that becomes the upstream, if any. */
  upstream: string | null;
  noVerify: boolean;
};

/** Pushing the checked-out branch to one or more remotes, and what follows a rejected push. */
export function usePush() {
  const repo = useRepo();
  const { id, refresh } = repo;
  const { run, notify } = app;
  const { isProtected } = useFlows();

  // The remote refused the push: offer to force it, leased on the remote tip just seen, or to update.
  const rejected = async (rejection: PushRejection, noVerify: boolean) => {
    const targetName = rejection.divergence?.target ?? rejection.upstream.replace(/^[^/]+\//, "");
    const forbidden = isProtected(targetName) ? `${targetName} is a protected branch: it is never force pushed.` : undefined;
    const choice = await dialogs.show(PushRejectedDialog, (close: (choice: RejectedChoice) => void) => ({ rejection, forbidden, onClose: close }));
    if (choice === "update") {
      await dialogs.show(PullDialog, (close) => ({ onClose: () => close() }));
    } else if (choice === "force" && rejection.divergence && !forbidden) {
      const divergence = rejection.divergence;
      const report = await run(`Force push ${divergence.source} to ${rejection.upstream}`, () => api.forcePushRejected(id, divergence, noVerify));
      refresh();
      if (report) notify("success", `Force pushed ${divergence.source} to ${rejection.upstream}`);
    }
  };

  /** Pushes HEAD's branch to each remote in turn; rejections are offered one after the other at the end. */
  const pushTo = async (remotes: string[], { target, force, upstream, noVerify }: PushOptions) => {
    const head = repo.info?.head;
    if (!head || !remotes.length) return;
    const forced = force && !isProtected(target);
    const rejections: PushRejection[] = [];
    const pushed: string[] = [];
    let upToDate = 0;
    for (const remote of remotes) {
      const caught: { rejection?: PushRejection } = {};
      const report: PushReport | undefined = await run(
        `Push ${head} to ${remote}/${target}`,
        () => api.push(id, { branch: head, remote, target, forceWithLease: forced, setUpstream: remote === upstream, noVerify }),
        {
          quiet: (e) => {
            const data = (e as IdeError | null)?.data;
            if (data?.type !== "pushRejected") return false;
            caught.rejection = data;
            return true;
          },
        },
      );
      if (caught.rejection) rejections.push(caught.rejection);
      else if (report?.refs.length && report.refs.every((r) => r.status === "upToDate")) upToDate++;
      else if (report) pushed.push(remote);
    }
    refresh();
    if (pushed.length) notify("success", `${forced ? "Force pushed" : "Pushed"} ${head} to ${pushed.join(" and ")}`);
    else if (upToDate && !rejections.length) notify("success", "Everything up to date");
    for (const rejection of rejections) await rejected(rejection, noVerify);
  };

  /** Pushes to every remote under the upstream's branch name; without an upstream, the first remote becomes it. */
  const pushToAll = async () => {
    const info = repo.info;
    if (!info?.head) return;
    const remotes = (await api.remotes(id).catch(() => [])).map((r) => r.name);
    if (!remotes.length) return notify("info", "This repository has no remotes");
    const tracking = info.upstreamTracking;
    const target = tracking?.branch ?? info.head;
    const upstream = info.upstream ? null : remotes[0];
    const unpushed = await api.unpushedPointers(id, info.upstream ?? null, "HEAD").catch(() => []);
    if (unpushed.length) {
      const list = unpushed.map((p) => `${p.path} (${shortId(p.commit)})`).join(", ");
      const go = await dialogs.confirm(
        "Submodule not pushed yet",
        `This push records ${list}, which ${unpushed.length === 1 ? "is" : "are"} not on the submodule's remote yet. Others could not check it out. Push anyway?`,
        "Push anyway",
        true,
      );
      if (!go) return;
    }
    await pushTo(remotes, { target, force: false, upstream, noVerify: false });
  };

  return { pushTo, pushToAll };
}
