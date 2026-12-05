import { listen } from "@tauri-apps/api/event";
import type { AppEvent, IdeError, LogQuery } from "../bindings";

export { commands as api } from "../bindings";
export type * from "../bindings";

export function errorMessage(e: unknown): string {
  if (typeof e === "string") return e;
  if (e && typeof e === "object" && "message" in e) return String((e as IdeError).message);
  return String(e);
}

export function onAppEvent(handler: (event: AppEvent) => void): () => void {
  let unlisten: (() => void) | undefined;
  let cancelled = false;
  listen<AppEvent>("app-event", (e) => handler(e.payload)).then((u) => {
    if (cancelled) u();
    else unlisten = u;
  });
  return () => {
    cancelled = true;
    unlisten?.();
  };
}

export function logQuery(patch: Partial<LogQuery>): LogQuery {
  return { branch: null, path: null, author: null, text: null, skip: 0, limit: 300, ...patch };
}

export function shortId(id: string | null | undefined): string {
  return id ? id.slice(0, 8) : "";
}

export function formatTime(ms: number | null | undefined): string {
  if (!ms) return "";
  const d = new Date(ms);
  const now = new Date();
  const time = d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  if (d.toDateString() === now.toDateString()) return `Today ${time}`;
  return `${d.toLocaleDateString()} ${time}`;
}

export function baseName(path: string): string {
  const i = path.lastIndexOf("/");
  return i < 0 ? path : path.slice(i + 1);
}

export function dirName(path: string): string {
  const i = path.lastIndexOf("/");
  return i < 0 ? "" : path.slice(0, i);
}
