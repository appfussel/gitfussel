<script lang="ts" module>
  import { GutterMarker } from "@codemirror/view";

  class Label extends GutterMarker {
    readonly text: string;
    readonly width: number;
    constructor(text: string, width: number) {
      super();
      this.text = text;
      this.width = width;
    }
    toDOM() {
      const span = document.createElement("span");
      span.textContent = this.text.padEnd(this.width, " ");
      return span;
    }
  }
</script>

<script lang="ts">
  import { Compartment, EditorState, type Extension } from "@codemirror/state";
  import { EditorView, gutter, lineNumbers, highlightActiveLine } from "@codemirror/view";
  import { untrack } from "svelte";
  import { base, loadLanguage } from "./DiffEditor.svelte";

  /** Plain editor; editable when `onChange` is given. */
  let {
    value,
    path,
    onChange,
    annotations,
    onAnnotationClick,
  }: {
    value: string;
    /** Picks the syntax highlighting. */
    path?: string;
    onChange?: (text: string) => void;
    /** One label per line, shown in a gutter (blame). */
    annotations?: string[];
    onAnnotationClick?: (line: number) => void;
  } = $props();

  let host: HTMLDivElement;
  let view: EditorView | null = null;
  const readOnly = $derived(onChange === undefined);

  // The editor is rebuilt when the document identity changes from outside.
  $effect(() => {
    const labels = annotations;
    const locked = readOnly;
    const file = path;
    return untrack(() => {
      const language = new Compartment();
      const extensions: Extension[] = [lineNumbers(), ...base, language.of([]), highlightActiveLine()];
      if (locked) extensions.push(EditorState.readOnly.of(true), EditorView.editable.of(false));
      extensions.push(
        EditorView.updateListener.of((u) => {
          if (u.docChanged) onChange?.(u.state.doc.toString());
        }),
      );
      if (labels) {
        const width = Math.max(...labels.map((a) => a.length), 1);
        extensions.unshift(
          gutter({
            class: "cm-blame",
            lineMarker: (v, line) => new Label(labels[v.state.doc.lineAt(line.from).number - 1] ?? "", width),
            initialSpacer: () => new Label("", width),
            domEventHandlers: {
              click: (v, line) => {
                onAnnotationClick?.(v.state.doc.lineAt(line.from).number - 1);
                return true;
              },
            },
          }),
        );
      }
      const created = new EditorView({ parent: host, state: EditorState.create({ doc: value, extensions }) });
      view = created;
      let alive = true;
      loadLanguage(file, language, () => (alive ? [created] : []));
      return () => {
        alive = false;
        created.destroy();
        view = null;
      };
    });
  });

  $effect(() => {
    const text = value;
    untrack(() => {
      const v = view;
      if (v && v.state.doc.toString() !== text) {
        v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: text } });
      }
    });
  });
</script>

<div class="pane editor" bind:this={host}></div>
