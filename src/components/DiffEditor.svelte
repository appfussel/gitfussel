<script lang="ts" module>
  import { HighlightStyle, LanguageDescription, syntaxHighlighting, type LanguageSupport } from "@codemirror/language";
  import { languages } from "@codemirror/language-data";
  import { Compartment, type Extension } from "@codemirror/state";
  import { EditorView } from "@codemirror/view";
  import { tags as t } from "@lezer/highlight";

  const theme = EditorView.theme({
    "&": { height: "100%", fontSize: "12.5px", color: "var(--ctp-text)", background: "var(--ctp-base)" },
    ".cm-scroller": { fontFamily: "var(--mono)", lineHeight: "1.6" },
    ".cm-gutters": { background: "var(--ctp-base)", color: "var(--ctp-overlay0)", border: "none" },
    ".cm-lineNumbers .cm-gutterElement": { padding: "0 10px 0 12px" },
    ".cm-activeLine": { background: "color-mix(in srgb, var(--ctp-surface0) 45%, transparent)" },
    ".cm-content": { caretColor: "var(--ctp-rosewater)" },
    ".cm-cursor": { borderLeftColor: "var(--ctp-rosewater)" },
    "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": {
      background: "color-mix(in srgb, var(--ctp-overlay2) 28%, transparent) !important",
    },
  });

  const color = (name: string) => `var(--ctp-${name})`;

  /** Catppuccin's editor colors, following the palette's style guide. */
  const highlight = HighlightStyle.define([
    { tag: [t.keyword, t.modifier, t.controlKeyword, t.operatorKeyword, t.definitionKeyword, t.moduleKeyword], color: color("mauve") },
    { tag: [t.string, t.special(t.string), t.character], color: color("green") },
    { tag: [t.regexp, t.escape], color: color("pink") },
    { tag: [t.number, t.bool, t.null, t.atom, t.constant(t.name), t.standard(t.name)], color: color("peach") },
    { tag: [t.comment, t.lineComment, t.blockComment, t.docComment], color: color("overlay2"), fontStyle: "italic" },
    { tag: [t.function(t.variableName), t.function(t.propertyName), t.macroName], color: color("blue") },
    { tag: [t.typeName, t.className, t.namespace, t.annotation], color: color("yellow") },
    { tag: [t.propertyName, t.attributeName], color: color("blue") },
    { tag: [t.definition(t.propertyName)], color: color("lavender") },
    { tag: [t.self, t.special(t.variableName)], color: color("red") },
    { tag: [t.operator, t.derefOperator], color: color("sky") },
    { tag: [t.punctuation, t.separator, t.bracket, t.angleBracket], color: color("overlay2") },
    { tag: t.tagName, color: color("blue") },
    { tag: t.attributeValue, color: color("green") },
    { tag: t.heading, color: color("red"), fontWeight: "bold" },
    { tag: [t.link, t.url], color: color("rosewater"), textDecoration: "underline" },
    { tag: t.emphasis, fontStyle: "italic" },
    { tag: t.strong, fontWeight: "bold" },
    { tag: t.strikethrough, textDecoration: "line-through" },
    { tag: [t.inserted], color: color("green") },
    { tag: [t.deleted], color: color("red") },
    { tag: [t.changed], color: color("peach") },
    { tag: t.invalid, color: color("red") },
  ]);

  export const base: Extension[] = [theme, syntaxHighlighting(highlight)];

  /** The languages of `@codemirror/language-data`, and those it lacks. */
  const LANGUAGES = [
    LanguageDescription.of({
      name: "Svelte",
      extensions: ["svelte"],
      load: () => import("@replit/codemirror-lang-svelte").then((m) => m.svelte()),
    }),
    ...languages,
  ];

  /** Loads the language for `path` lazily and puts it into `slot` of every given view. */
  export function loadLanguage(path: string | undefined, slot: Compartment, views: () => EditorView[]) {
    if (!path) return;
    const description = LanguageDescription.matchFilename(LANGUAGES, path);
    if (!description) return;
    description.load().then(
      (support: LanguageSupport) => views().forEach((v) => v.dispatch({ effects: slot.reconfigure(support) })),
      () => {},
    );
  }

  export type DiffMode = "split" | "unified";

  /** Steps through the changes of a diff; each returns false when there is no change that way. */
  export type DiffNavigator = { next: () => boolean; previous: () => boolean };
</script>

<script lang="ts">
  import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
  import { getChunks, MergeView, presentableDiff, unifiedMergeView, type DiffConfig } from "@codemirror/merge";
  import { EditorState } from "@codemirror/state";
  import { highlightActiveLine, keymap, lineNumbers } from "@codemirror/view";
  import { untrack } from "svelte";
  import { diffControls, setPicks, type DiffControls } from "./diffControls";
  import { hunkChanges } from "../lib/hunks";
  import { syncScrollLeft } from "../lib/scrollSync";

  /** Two-way diff of `original` and `modified`. */
  let {
    original,
    modified,
    mode,
    path,
    controls,
    collapse = true,
    startAt,
    navigator,
    onPosition,
    onEdit,
  }: {
    original: string;
    modified: string;
    mode: DiffMode;
    path?: string;
    /** Hunks from the backend with commit checkboxes and rollback arrows (side by side only). */
    controls?: DiffControls;
    /** Fold unchanged lines away. */
    collapse?: boolean;
    /** Jump to the first or last change once the editor is built. */
    startAt?: "first" | "last";
    navigator?: { current: DiffNavigator | null };
    /** The change last jumped to (-1 for none) and the number of changes. */
    onPosition?: (index: number, count: number) => void;
    /** Makes the new side editable; called with its text on every change. */
    onEdit?: (text: string) => void;
  } = $props();

  let host: HTMLDivElement;
  let views: EditorView[] = [];
  /** Where the last editor was scrolled, so a rebuild of the same file stays there. */
  let kept: { path?: string; mode: DiffMode; top: number; left: number } | null = null;
  const hunks = $derived(controls?.hunks);
  const pickable = $derived(controls?.picks !== undefined);
  const revertable = $derived(controls?.onRevert !== undefined);
  const picks = $derived(controls?.picks);
  const editing = $derived(onEdit !== undefined);
  /** The edited text and what it was typed over, so switching the mode or folding keeps it. */
  let draft: { path?: string; base: string; text: string } | null = null;

  /** The editor shown: what it was built for, its text, and how to hand it new hunks. */
  type Live = { key: string; hunks: boolean; text: () => string; setHunks: (hunks: DiffControls["hunks"]) => void; destroy: () => void };
  let live: Live | null = null;

  // Rebuilt only when what it shows changes, not for equal values handed down again by a refresh.
  const shown = $derived(JSON.stringify({ original, modified, mode, path, hunks, collapse, pickable, revertable, editing }));
  $effect(() => {
    void shown;
    untrack(() => {
      const key = JSON.stringify({ original, mode, path, collapse, pickable, revertable, editing });
      // The file read again after typing in it: only the hunks are new, the editor stays.
      if (live && live.key === key && live.hunks === !!hunks && live.text() === modified) {
        if (hunks) live.setHunks(hunks);
        return;
      }
      live?.destroy();
      if (!editing || draft?.path !== path || draft?.base !== modified) draft = null;
      live = { key, hunks: !!hunks, ...build(original, modified, draft?.text ?? modified, mode, path, hunks, collapse, revertable, editing) };
    });
  });
  $effect(() => () => {
    live?.destroy();
    live = null;
  });

  function build(
    original: string,
    modified: string,
    text: string,
    mode: DiffMode,
    path: string | undefined,
    hunks: DiffControls["hunks"] | undefined,
    collapse: boolean,
    revertable: boolean,
    editing: boolean,
  ) {
    const parent = host;
    const language = new Compartment();
    const readOnly = [EditorState.readOnly.of(true), EditorView.editable.of(false)];
    const extensions = [...base, language.of([]), ...readOnly];
    const editable = [
      ...base,
      language.of([]),
      history(),
      keymap.of([...defaultKeymap, ...historyKeymap, indentWithTab]),
      highlightActiveLine(),
      EditorView.updateListener.of((u) => {
        if (!u.docChanged) return;
        const typed = u.state.doc.toString();
        draft = { path, base: modified, text: typed };
        onEdit?.(typed);
      }),
    ];
    const newSide = editing ? editable : extensions;
    // Show the backend's hunks, so the blocks match what a partial commit refers to.
    const diffConfig: DiffConfig | undefined = hunks && {
      override: (a, b) => (a === original && b === modified ? hunkChanges(a, b, hunks) : presentableDiff(a, b)),
    };
    const forwardOf = (hunks: DiffControls["hunks"]): DiffControls => ({
      hunks,
      picks: controls?.picks,
      onToggleHunk: (i) => controls?.onToggleHunk(i),
      onToggleLine: (i, side, offset) => controls?.onToggleLine(i, side, offset),
      onRevert: revertable ? (i) => controls?.onRevert?.(i) : undefined,
    });
    const forward = hunks && forwardOf(hunks);
    const gutters = { a: new Compartment(), b: new Compartment() };
    const folding = collapse ? { margin: 3, minSize: 6 } : undefined;
    let alive = true;
    const keep = (scroller: HTMLElement) => (kept = { path, mode, top: scroller.scrollTop, left: scroller.scrollLeft });
    const restore = (scroller: HTMLElement) => {
      if (startAt || !kept || kept.path !== path || kept.mode !== mode) return;
      const { top, left } = kept;
      const apply = () => alive && scroller.scrollTo(left, top);
      apply();
      // Again once the lines are measured, in case the first guess at their heights was too short.
      requestAnimationFrame(apply);
    };
    // Changes are counted on the new side, which both modes show.
    const navigate = (target: EditorView) => {
      const chunksOf = () => getChunks(target.state)?.chunks ?? [];
      const chunks = chunksOf();
      let index = -1;
      const go = (i: number) => {
        // Read again, since edits move the changes.
        const chunks = chunksOf();
        if (i < 0 || i >= chunks.length) return false;
        index = i;
        const pos = Math.min(chunks[i].fromB, target.state.doc.length);
        target.dispatch({ selection: { anchor: pos }, effects: EditorView.scrollIntoView(pos, { y: "center" }) });
        onPosition?.(index, chunks.length);
        return true;
      };
      if (navigator) navigator.current = { next: () => go(index + 1), previous: () => go(index - 1) };
      onPosition?.(-1, chunks.length);
      if (startAt === "first") go(0);
      else if (startAt === "last") go(chunks.length - 1);
    };
    if (mode === "split") {
      const view = new MergeView({
        a: { doc: original, extensions: [gutters.a.of(forward ? diffControls("a", forward) : lineNumbers()), ...extensions] },
        b: { doc: text, extensions: [gutters.b.of(forward ? diffControls("b", forward) : lineNumbers()), ...newSide] },
        parent,
        collapseUnchanged: folding,
        gutter: true,
        diffConfig,
      });
      views = [view.a, view.b];
      const unsync = syncScrollLeft([view.a.scrollDOM, view.b.scrollDOM]);
      navigate(view.b);
      restore(view.dom);
      loadLanguage(path, language, () => (alive ? [view.a, view.b] : []));
      return {
        text: () => view.b.state.doc.toString(),
        setHunks: (hunks: DiffControls["hunks"]) => {
          const next = forwardOf(hunks);
          view.a.dispatch({ effects: gutters.a.reconfigure(diffControls("a", next)) });
          view.b.dispatch({ effects: gutters.b.reconfigure(diffControls("b", next)) });
        },
        destroy: () => {
          keep(view.dom);
          unsync();
          alive = false;
          views = [];
          view.destroy();
        },
      };
    }
    const view = new EditorView({
      parent,
      state: EditorState.create({
        doc: text,
        extensions: [
          lineNumbers(),
          ...newSide,
          unifiedMergeView({ original, mergeControls: false, collapseUnchanged: folding, diffConfig }),
        ],
      }),
    });
    navigate(view);
    restore(view.scrollDOM);
    loadLanguage(path, language, () => (alive ? [view] : []));
    return {
      text: () => view.state.doc.toString(),
      // Without gutter controls, the hunks only shape the diff, which follows the typing anyway.
      setHunks: () => {},
      destroy: () => {
        keep(view.scrollDOM);
        alive = false;
        view.destroy();
      },
    };
  }

  // Picks change without rebuilding the editor.
  const pickKey = $derived(JSON.stringify(picks));
  $effect(() => {
    void pickKey;
    untrack(() => {
      for (const v of views) v.dispatch({ effects: setPicks.of(picks) });
    });
  });
</script>

<div class="pane editor diff-editor" bind:this={host}></div>
