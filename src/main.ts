import { mount } from "svelte";
import App from "./App.svelte";
import { api, errorMessage } from "./lib/api";
import { app } from "./lib/app.svelte";
import { initTheme } from "uifussel/lib/theme";
import { startTrace, traceStep } from "./lib/trace";
import "uifussel/styles/index.css";
import "./styles/index.css";

initTheme();

/** Message and stack of an error; the webview's stack leaves the message out. */
const describe = (e: unknown, fallback: string) =>
  e instanceof Error ? (e.stack ? `${e.message}\n${e.stack}` : e.message) : fallback;

// Errors no toast reports still go to the log file, for bug reports.
window.addEventListener("error", (e) => api.logError(describe(e.error, e.message)).catch(() => {}));
window.addEventListener("unhandledrejection", (e) => api.logError(`Unhandled: ${describe(e.reason, errorMessage(e.reason))}`).catch(() => {}));

// The webview's own menu (Inspect, Reload) is no use here; text fields keep theirs for copy and paste.
window.addEventListener("contextmenu", (e) => {
  const target = e.target as HTMLElement | null;
  if (target?.closest("input, textarea, [contenteditable='true'], .cm-content")) return;
  if (window.getSelection()?.toString()) return;
  e.preventDefault();
});

// Asked before anything else calls the backend, so the trace sees the start too.
api
  .traceEnabled()
  .catch(() => false)
  .then((tracing) => {
    if (tracing) startTrace();
    traceStep(tracing, "starting");
    app.start();
    mount(App, { target: document.getElementById("app")! });
    traceStep(tracing, "mounted");
    requestAnimationFrame(() => traceStep(tracing, "first frame"));
  });
