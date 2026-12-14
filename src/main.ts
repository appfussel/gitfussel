import { mount } from "svelte";
import App from "./App.svelte";
import { app } from "./lib/app.svelte";
import { initTheme } from "./lib/theme";
import "./catppuccin.css";
import "./styles/index.css";

initTheme();
app.start();

// The webview's own menu (Inspect, Reload) is no use here; text fields keep theirs for copy and paste.
window.addEventListener("contextmenu", (e) => {
  const target = e.target as HTMLElement | null;
  if (target?.closest("input, textarea, [contenteditable='true'], .cm-content")) return;
  if (window.getSelection()?.toString()) return;
  e.preventDefault();
});

mount(App, { target: document.getElementById("app")! });
