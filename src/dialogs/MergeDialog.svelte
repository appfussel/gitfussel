<script lang="ts" module>
  /** Maps a line through the chunks from one pane to another: unchanged stretches line up one to one. */
  function mapLine(line: number, anchors: [number, number, number, number][]) {
    let found: [number, number, number, number] | undefined;
    for (const a of anchors) {
      if (a[0] > line) break;
      found = a;
    }
    if (!found) return line;
    const [fromA, toA, fromB, toB] = found;
    return line < toA ? fromB + Math.min(line - fromA, Math.max(toB - fromB - 1, 0)) : toB + (line - toA);
  }
</script>

<script lang="ts">
  import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
  import { Compartment, EditorState, type Extension } from "@codemirror/state";
  import { EditorView, highlightActiveLine, keymap, lineNumbers } from "@codemirror/view";
  import { untrack } from "svelte";
  import { base, loadLanguage } from "../components/DiffEditor.svelte";
  import Icon from "uifussel/components/Icon.svelte";
  import Modal from "uifussel/components/Modal.svelte";
  import Split from "uifussel/components/Split.svelte";
  import ViewMenu from "../components/ViewMenu.svelte";
  import MenuToggle from "../components/MenuToggle.svelte";
  import { chunkField, initialResult, isResolved, kindOf, lineStart, resolveChunks, resultExtensions, setChunks as replaceChunks, sideExtensions, sideStart, type ChunkAction, type ChunkHandler, type ResultChunk, type Side } from "../components/mergeEditor";
  import { sideLabels } from "./ConflictsDialog.svelte";
  import { ArrowDownIcon, ArrowUpIcon, EyeIcon, WandIcon } from "../lib/icons";
  import { api, errorMessage, type MergeVersions } from "../lib/api";
  import { mergeChunks, mergeTexts, type MergeChunk } from "../lib/merge3";
  import { describeCommit, useOperation } from "../lib/operation.svelte";
  import { syncScrollLeft } from "../lib/scrollSync";
  import { stored } from "uifussel/lib/stored.svelte";
  import { app } from "../lib/app.svelte";
  import { dialogs } from "uifussel/lib/dialogs.svelte";
  import { useRepo } from "../lib/repo.svelte";

  type Views = { ours: EditorView; result: EditorView; theirs: EditorView; meta: MergeChunk[]; act: (actions: ChunkAction[]) => void };

  /** Three-way merge as IDEA does it: yours | result | theirs, changes taken in with the arrows. */
  let { path, onClose }: { path: string; onClose: () => void } = $props();

  const repo = useRepo();
  const { run } = app;
  const { confirm } = dialogs;
  const operation = useOperation();
  let versions = $state.raw<MergeVersions | null>(null);
  let error = $state<string | null>(null);
  let chunks = $state.raw<ResultChunk[]>([]);
  let current = $state(-1);
  let menu = $state(false);
  const autoApply = stored("merge.autoApply", true);
  const syncScroll = stored("merge.syncScroll", true);
  let views: Views | null = null;
  /** The result was changed, by an arrow or by typing. */
  let touched = false;
  let oursHost = $state<HTMLDivElement>();
  let resultHost = $state<HTMLDivElement>();
  let theirsHost = $state<HTMLDivElement>();
  let leftBands = $state<SVGSVGElement>();
  let rightBands = $state<SVGSVGElement>();

  $effect(() => {
    api.mergeVersions(repo.id, path).then(
      (v) => (versions = v),
      (e) => (error = errorMessage(e)),
    );
  });

  const textual = $derived(versions && !versions.binary && versions.ours !== null && versions.theirs !== null);
  const labels = $derived(sideLabels(versions?.sides));

  const goTo = (index: number) => {
    const v = views;
    const c = v?.result.state.field(chunkField)[index];
    if (!v || !c) return;
    current = index;
    v.result.dispatch({ selection: { anchor: c.from }, effects: EditorView.scrollIntoView(c.from, { y: "center" }) });
    for (const side of ["ours", "theirs"] as Side[]) {
      const pos = sideStart(v[side], v.meta[index], side);
      v[side].dispatch({ effects: EditorView.scrollIntoView(pos, { y: "center" }) });
    }
  };

  // Rebuilt only for another file; the auto-apply option counts from the next file on.
  $effect(() => {
    const loaded = versions;
    const hosts = { ours: oursHost, result: resultHost, theirs: theirsHost };
    if (!textual || !loaded || !hosts.ours || !hosts.result || !hosts.theirs) return;
    return untrack(() => build(loaded, hosts.ours!, hosts.result!, hosts.theirs!));
  });

  function build(versions: MergeVersions, oursHost: HTMLDivElement, resultHost: HTMLDivElement, theirsHost: HTMLDivElement) {
    const texts = mergeTexts(versions.base ?? "", versions.ours!, versions.theirs!);
    const meta = mergeChunks(texts);
    const init = initialResult(texts, meta, autoApply.value);
    const handler: ChunkHandler = { current: () => {} };
    let redraw = () => {};
    const language = new Compartment();
    const readOnly = [EditorState.readOnly.of(true), EditorView.editable.of(false)];
    const make = (parent: HTMLElement, doc: string, extensions: Extension[]) =>
      new EditorView({ parent, state: EditorState.create({ doc, extensions: [...extensions, ...base, language.of([])] }) });

    const ours = make(oursHost, texts.ours.join(""), [lineNumbers(), ...readOnly, sideExtensions("ours", meta, init.chunks, handler)]);
    const theirs = make(theirsHost, texts.theirs.join(""), [sideExtensions("theirs", meta, init.chunks, handler), lineNumbers(), ...readOnly]);
    const result = make(resultHost, init.doc, [
      resultExtensions(meta, init.chunks, handler),
      lineNumbers(),
      history(),
      keymap.of([...defaultKeymap, ...historyKeymap, indentWithTab]),
      highlightActiveLine(),
      EditorView.updateListener.of((u) => {
        if (u.docChanged) touched = true;
        const next = u.state.field(chunkField);
        const before = u.startState.field(chunkField);
        if (next === before) return;
        chunks = next;
        redraw();
        // The side panes only show what became of each change.
        const states = (cs: ResultChunk[]) => cs.map((c) => `${c.ours}/${c.theirs}/${!!c.edited}`).join();
        if (states(next) !== states(before)) for (const side of [ours, theirs]) side.dispatch({ effects: replaceChunks.of(next) });
      }),
    ]);
    const act = (actions: ChunkAction[]) => {
      const spec = resolveChunks(result.state, texts, meta, actions);
      if (spec) result.dispatch(spec);
    };
    handler.current = (index, side, ignore) => act([{ index, side, ignore }]);
    views = { ours, result, theirs, meta, act };
    chunks = init.chunks;
    let alive = true;
    loadLanguage(path, language, () => (alive ? [ours, result, theirs] : []));

    // Bands between the panes join each change to its place in the result, as IDEA draws them.
    const vertical = (v: EditorView, from: number, to: number, top: number): [number, number] => {
      const at = (y: number) => y + v.documentTop - top;
      if (from >= to) {
        const block = v.lineBlockAt(from);
        const y = at(from > block.from ? block.bottom : block.top);
        return [y, y];
      }
      return [at(v.lineBlockAt(from).top), at(v.lineBlockAt(to - 1).bottom)];
    };
    const draw = (svg: SVGSVGElement | undefined, side: Side) => {
      if (!svg) return;
      const box = svg.getBoundingClientRect();
      const w = box.width;
      const view = side === "ours" ? ours : theirs;
      const paths = result.state.field(chunkField).map((c, i) => {
        const m = meta[i];
        // A dropped change has nothing in the result to point at.
        if (!(side === "ours" ? m.oursChanged : m.theirsChanged) || c[side] === "ignored") return "";
        const [s1, s2] = vertical(view, lineStart(view.state.doc, m[side].from), lineStart(view.state.doc, m[side].to), box.top);
        const [r1, r2] = vertical(result, c.from, c.to, box.top);
        const [l1, l2, e1, e2] = side === "ours" ? [s1, s2, r1, r2] : [r1, r2, s1, s2];
        if (Math.max(l2, e2) < 0 || Math.min(l1, e1) > box.height) return "";
        const mid = w / 2;
        const resolved = c[side] !== "open";
        // A resolved band is only its two curves; an open one is filled.
        const d = resolved
          ? `M0 ${l1} C${mid} ${l1} ${mid} ${e1} ${w} ${e1} M0 ${l2} C${mid} ${l2} ${mid} ${e2} ${w} ${e2}`
          : `M0 ${l1} C${mid} ${l1} ${mid} ${e1} ${w} ${e1} L${w} ${e2} C${mid} ${e2} ${mid} ${l2} 0 ${l2} Z`;
        const cls = `cm-merge-chunk cm-merge-${kindOf(m, side)}${resolved ? " cm-merge-resolved" : ""}`;
        return `<path class="${cls}" d="${d}"/>`;
      });
      svg.innerHTML = paths.join("");
    };
    let frame = 0;
    redraw = () => {
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        draw(leftBands, "ours");
        draw(rightBands, "theirs");
      });
    };
    const resize = new ResizeObserver(redraw);
    [ours, result, theirs].forEach((v) => resize.observe(v.scrollDOM));
    redraw();

    // Scrolling one pane moves the others to the matching lines.
    let owner: EditorView | null = null;
    let until = 0;
    const anchors = (side: Side, reverse: boolean): [number, number, number, number][] => {
      const doc = result.state.doc;
      const line = (pos: number) => doc.lineAt(Math.min(pos, doc.length)).number - 1;
      return result.state.field(chunkField).map((c, i) => {
        const r = meta[i][side];
        return reverse ? [r.from, r.to, line(c.from), line(c.to)] : [line(c.from), line(c.to), r.from, r.to];
      });
    };
    const topLine = (v: EditorView) => {
      const top = v.scrollDOM.scrollTop - v.documentPadding.top;
      const block = v.lineBlockAtHeight(Math.max(top, 0));
      return { line: v.state.doc.lineAt(block.from).number - 1, fraction: block.height ? (top - block.top) / block.height : 0 };
    };
    const scrollTo = (v: EditorView, line: number, fraction: number) => {
      const n = Math.max(0, Math.min(line, v.state.doc.lines - 1));
      const block = v.lineBlockAt(v.state.doc.line(n + 1).from);
      v.scrollDOM.scrollTop = block.top + fraction * block.height + v.documentPadding.top;
    };
    const follow = (source: EditorView) => () => {
      redraw();
      const now = performance.now();
      if (!syncScroll.value || (owner !== source && now < until)) return;
      owner = source;
      until = now + 150;
      const { line, fraction } = topLine(source);
      if (source === result) {
        scrollTo(ours, mapLine(line, anchors("ours", false)), fraction);
        scrollTo(theirs, mapLine(line, anchors("theirs", false)), fraction);
      } else {
        const side: Side = source === ours ? "ours" : "theirs";
        const resultLine = mapLine(line, anchors(side, true));
        scrollTo(result, resultLine, fraction);
        const other = side === "ours" ? theirs : ours;
        scrollTo(other, mapLine(resultLine, anchors(side === "ours" ? "theirs" : "ours", false)), fraction);
      }
    };
    const unsync = syncScrollLeft([ours.scrollDOM, result.scrollDOM, theirs.scrollDOM], () => syncScroll.value);
    const listeners = [ours, result, theirs].map((v) => {
      const listener = follow(v);
      v.scrollDOM.addEventListener("scroll", listener);
      return () => v.scrollDOM.removeEventListener("scroll", listener);
    });

    // Start at the first thing to decide.
    const first = init.chunks.findIndex((c) => !isResolved(c));
    requestAnimationFrame(() => alive && first >= 0 && goTo(first));

    return () => {
      alive = false;
      listeners.forEach((off) => off());
      unsync();
      resize.disconnect();
      cancelAnimationFrame(frame);
      views = null;
      ours.destroy();
      result.destroy();
      theirs.destroy();
    };
  }

  const open = $derived(chunks.map((c, i) => (isResolved(c) ? -1 : i)).filter((i) => i >= 0));
  // Once one side of a conflict is taken, what is left is a plain change.
  const conflicts = $derived(chunks.filter((c, i) => !c.edited && c.ours === "open" && c.theirs === "open" && views?.meta[i]?.conflict).length);
  const simple = $derived(open.filter((i) => !views?.meta[i]?.conflict));
  const next = $derived(open.find((i) => i > current));
  const previous = $derived([...open].reverse().find((i) => i < current));

  const applySimple = () => views?.act(simple.map((index) => ({ index, side: chunks[index].ours === "open" ? "ours" : "theirs" })));

  const accept = async (side: "ours" | "theirs") => {
    await run(`Accept ${side === "ours" ? labels.yours : labels.theirs} for ${path}`, () => api.acceptConflictSide(repo.id, [path], side));
    repo.refresh();
    onClose();
  };

  const apply = async () => {
    const v = views;
    if (!v || !versions) return;
    if (open.length > 0 && !(await confirm("Unresolved changes", `${open.length} change(s) are not resolved yet. Save the result anyway?`, "Save"))) return;
    const text = v.result.state.doc.toString();
    const crlf = (versions.ours ?? versions.theirs ?? "").includes("\r\n");
    const content = crlf ? text.replace(/\n/g, "\r\n") : text;
    const ok = await run(`Resolve ${path}`, () => api.resolveConflict(repo.id, path, content).then(() => true));
    repo.refresh();
    if (ok) onClose();
  };

  // Escape, the backdrop, × and Cancel would throw away a result worked on.
  let closing = false;
  const close = async () => {
    if (closing) return;
    closing = true;
    try {
      if (!touched || (await confirm("Discard the result?", `Your changes to the merge result of ${path} will be lost.`, "Discard", true))) onClose();
    } finally {
      closing = false;
    }
  };

  const step = $derived(describeCommit(operation.current));
  const status = $derived(
    open.length === 0
      ? "All changes have been processed"
      : `${open.length} change${open.length === 1 ? "" : "s"} · ${conflicts} conflict${conflicts === 1 ? "" : "s"} left`,
  );
</script>

<Modal title={`Merge Revisions for ${path}`} onClose={close} wide="full">
  {#snippet footer()}
    <button onclick={() => accept("ours")}>Accept Yours</button>
    <button onclick={() => accept("theirs")}>Accept Theirs</button>
    <span class="spacer"></span>
    <button onclick={close}>Cancel</button>
    <button class="primary" onclick={apply} disabled={!textual}>Apply</button>
  {/snippet}
  {#if error}<p class="error-text">{error}</p>{/if}
  {#if versions && !textual}
    <p>
      {versions.binary
        ? "This is a binary file: accept one side."
        : versions.ours === null
          ? `${labels.yours} deleted this file and ${labels.theirs} changed it: accept one side.`
          : `${labels.theirs} deleted this file and ${labels.yours} changed it: accept one side.`}
    </p>
  {/if}
  {#if textual}
    <div class="pane merge-view">
      <div class="merge-toolbar">
        <button class="icon" title="Previous Change" disabled={previous === undefined} onclick={() => previous !== undefined && goTo(previous)}>
          <Icon of={ArrowUpIcon} />
        </button>
        <button class="icon" title="Next Change" disabled={next === undefined} onclick={() => next !== undefined && goTo(next)}>
          <Icon of={ArrowDownIcon} />
        </button>
        <button class="icon" title="Apply All Non-Conflicting Changes" disabled={simple.length === 0} onclick={applySimple}>
          <Icon of={WandIcon} />
        </button>
        <span class="view-options">
          <button class="icon with-arrow{menu ? ' active' : ''}" title="Options" onclick={() => (menu = !menu)}>
            <Icon of={EyeIcon} />
          </button>
          {#if menu}
            <ViewMenu onClose={() => (menu = false)}>
              <MenuToggle checked={autoApply.value} onClick={() => (autoApply.value = !autoApply.value)}>Apply non-conflicting changes on open</MenuToggle>
              <MenuToggle checked={syncScroll.value} onClick={() => (syncScroll.value = !syncScroll.value)}>Synchronize scrolling</MenuToggle>
            </ViewMenu>
          {/if}
        </span>
        {#if step}<span class="muted ellipsis merge-step">{step}</span>{/if}
        <span class="spacer"></span>
        <span class="merge-status{open.length === 0 ? ' done' : conflicts > 0 ? ' conflicts' : ''}">{status}</span>
      </div>
      <Split id="merge.left" dir="row" ratio initial={1 / 3} min={200} class="merge-columns">
        {#snippet first()}
          <section>
            <h4>Changes from {labels.yours}</h4>
            <div class="pane editor merge-editor" bind:this={oursHost}></div>
          </section>
        {/snippet}
        {#snippet second()}
          <Split id="merge.middle" dir="row" ratio initial={1 / 2} min={200}>
            {#snippet first()}
              <section>
                <h4>Result <span class="muted merge-hint">· editable, typed changes count as resolved</span></h4>
                <div class="merge-result">
                  <svg class="merge-connector" bind:this={leftBands}></svg>
                  <div class="pane editor merge-editor" bind:this={resultHost}></div>
                  <svg class="merge-connector" bind:this={rightBands}></svg>
                </div>
              </section>
            {/snippet}
            {#snippet second()}
              <section>
                <h4>Changes from {labels.theirs}</h4>
                <div class="pane editor merge-editor" bind:this={theirsHost}></div>
              </section>
            {/snippet}
          </Split>
        {/snippet}
      </Split>
    </div>
  {/if}
</Modal>
