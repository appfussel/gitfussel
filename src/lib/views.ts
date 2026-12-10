import { BranchIcon, DiffIcon, HistoryIcon, LfsIcon, LogIcon, RemoteIcon, StashesIcon, SubmoduleIcon, TagIcon, WorktreeIcon, type IconType } from "./icons";
import type { ShortcutId } from "./shortcuts.svelte";

/** The views of a repository window, in tab order. */
export const VIEWS = ["Changes", "Branches", "Log", "Reflog", "Stashes", "Tags", "Worktrees", "Remotes", "Submodules", "LFS"] as const;
export type View = (typeof VIEWS)[number];

export const VIEW_ICONS: Record<View, IconType> = {
  Changes: DiffIcon,
  Branches: BranchIcon,
  Log: LogIcon,
  Reflog: HistoryIcon,
  Stashes: StashesIcon,
  Tags: TagIcon,
  Worktrees: WorktreeIcon,
  Remotes: RemoteIcon,
  Submodules: SubmoduleIcon,
  LFS: LfsIcon,
};

// "branches" is taken by the branch popup.
export const shortcutOf = (v: View): ShortcutId => (v === "Branches" ? "branchesView" : (v.toLowerCase() as Lowercase<Exclude<View, "Branches">>));
