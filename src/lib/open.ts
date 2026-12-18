import { api } from "./api";
import { app } from "./app.svelte";
import type { MenuItem } from "uifussel/lib/contextMenu.svelte";
import { OpenEditorIcon, RevealIcon } from "./icons";

/** `root` and a repository-relative path, as the file system wants it. */
export const inRepo = (root: string, path: string) => `${root.replace(/[\\/]$/, "")}/${path.replace(/\/$/, "")}`;

export const openInEditor = (path: string) => app.run("Open in editor", () => api.openInEditor(path));
export const revealInFileManager = (path: string) => app.run("Show in file manager", () => api.revealInFileManager(path));

/** "Open in Editor" and "Show in File Manager" for a file or folder; `missing` says why it cannot be opened. */
export const openItems = (path: string, missing: string | false = false): MenuItem[] => [
  { label: "Open in Editor", icon: OpenEditorIcon, disabled: missing, run: () => openInEditor(path) },
  { label: "Show in File Manager", icon: RevealIcon, disabled: missing, run: () => revealInFileManager(path) },
];
