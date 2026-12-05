import type { Commit, RebaseEntry } from "./api";

const PREFIX = /^(fixup|squash|amend)! /;

type Kind = "fixup" | "squash" | "amend";
type Group = { target: Commit; members: { commit: Commit; kind: Kind }[] };

/** The subject a `fixup! …` commit points at, with every prefix taken off; null for other commits. */
export function fixupTarget(summary: string): { kind: Kind; subject: string } | null {
  const match = PREFIX.exec(summary);
  if (!match) return null;
  let subject = summary;
  while (PREFIX.test(subject)) subject = subject.replace(PREFIX, "");
  return { kind: match[1] as Kind, subject };
}

/**
 * The rebase todo `git rebase --autosquash` makes of `oldestFirst`: every `fixup!`, `squash!`
 * and `amend!` commit moves behind the earlier commit whose subject (or hash prefix) it names.
 * `message` gives a commit's full message, for the groups whose message changes.
 */
export async function autosquash(oldestFirst: Commit[], message: (c: Commit) => Promise<string>): Promise<{ entries: RebaseEntry[]; folded: number }> {
  const groups: Group[] = [];
  let folded = 0;
  for (const commit of oldestFirst) {
    const target = fixupTarget(commit.summary);
    if (target) {
      const hash = /^[0-9a-f]{4,40}$/.test(target.subject) ? target.subject : null;
      const group = groups.find((g) => !fixupTarget(g.target.summary) && (g.target.summary === target.subject || (hash && g.target.id.startsWith(hash))));
      if (group) {
        group.members.push({ commit, kind: target.kind });
        folded++;
        continue;
      }
    }
    groups.push({ target: commit, members: [] });
  }
  const entries: RebaseEntry[] = [];
  for (const g of groups) {
    entries.push({ commit: g.target.id, action: "pick", message: null });
    if (!g.members.length) continue;
    g.members.forEach((m) => entries.push({ commit: m.commit.id, action: m.kind === "squash" ? "squash" : "fixup", message: null }));
    // A fixup keeps the target's message; squash adds its own text, amend replaces it.
    if (!g.members.some((m) => m.kind !== "fixup")) continue;
    let text = (await message(g.target)).trim();
    for (const m of g.members) {
      if (m.kind === "fixup") continue;
      const body = (await message(m.commit)).trim().split("\n").slice(1).join("\n").trim();
      if (m.kind === "amend") text = body || text;
      else if (body) text = `${text}\n\n${body}`;
    }
    entries[entries.length - 1].message = text;
  }
  return { entries, folded };
}
