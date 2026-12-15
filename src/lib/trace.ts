import { commands } from "../bindings";

/** How often the UI writes its heartbeat to the log. */
const TICK = 2000;
/** Calls running longer than this are listed in the heartbeat. */
const SLOW = 1000;

type Call = (...args: unknown[]) => Promise<unknown>;

/**
 * Times every backend call and writes them to the log with a heartbeat, while tracing is on.
 * The heartbeat's lag shows how long the UI thread was blocked; a missing heartbeat, that it hangs.
 */
export function startTrace() {
  const table = commands as unknown as Record<string, Call>;
  const send = table.traceFrontend;
  const done = new Map<string, { count: number; ms: number }>();
  const running = new Map<number, { name: string; since: number }>();
  let next = 0;
  let focus = 0;

  for (const [name, call] of Object.entries(table)) {
    if (name.startsWith("trace")) continue;
    table[name] = (...args) => {
      const id = next++;
      const since = performance.now();
      running.set(id, { name, since });
      return call(...args).finally(() => {
        running.delete(id);
        const entry = done.get(name) ?? { count: 0, ms: 0 };
        entry.count++;
        entry.ms += performance.now() - since;
        done.set(name, entry);
      });
    };
  }

  window.addEventListener("focus", () => focus++);
  let last = performance.now();
  setInterval(() => {
    const now = performance.now();
    const lag = Math.round(now - last - TICK);
    last = now;
    const calls = [...done].map(([name, c]) => `${name}×${c.count} (${Math.round(c.ms)} ms)`);
    const slow = [...running.values()].filter((r) => now - r.since >= SLOW).map((r) => `${r.name} for ${((now - r.since) / 1000).toFixed(1)} s`);
    let line = `heartbeat: lag ${lag} ms, ${document.hasFocus() ? "focused" : "unfocused"}, ${focus} focus events, ${calls.length ? calls.join(", ") : "no calls"}`;
    if (slow.length) line += `; waiting: ${slow.join(", ")}`;
    done.clear();
    focus = 0;
    send(line).catch(() => {});
  }, TICK);
}

/** Writes a step of the UI's start to the log, while tracing is on. */
export function traceStep(on: boolean, step: string) {
  if (on) commands.traceFrontend(step).catch(() => {});
}
