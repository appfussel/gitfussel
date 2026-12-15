import { invertedEffects } from "@codemirror/commands";
import { EditorState, RangeSet, type ChangeSet, StateEffect, StateField, type Extension, type Range, type Text, type TransactionSpec } from "@codemirror/state";
import { Decoration, EditorView, gutter, GutterMarker, gutterLineClass } from "@codemirror/view";
import { changeKind, rangeText, type MergeChunk, type MergeTexts } from "../lib/merge3";

/** What became of one side's change in a chunk; `none` when that side did not change it. */
export type SideState = "none" | "open" | "applied" | "ignored";

/**
 * A chunk as it stands in the result: its range there and what happened to each side.
 * `edited` when its text was typed in the result; that resolves it as well.
 */
export type ResultChunk = { from: number; to: number; ours: SideState; theirs: SideState; edited?: boolean };

export type Side = "ours" | "theirs";

export const isResolved = (c: ResultChunk) => !!c.edited || (c.ours !== "open" && c.theirs !== "open");

/** Called by the gutter arrows: take a side's change into the result, or drop it. */
export type ChunkHandler = { current: (index: number, side: Side, ignore: boolean) => void };

const mapChunks = (chunks: ResultChunk[], map: (pos: number, assoc: number) => number) =>
  chunks.map((c) => ({ ...c, from: map(c.from, -1), to: map(c.to, 1) }));

/** Replaces the chunk list; positions are in the document after the transaction's changes. */
export const setChunks = StateEffect.define<ResultChunk[]>({
  map: (value, mapping) => mapChunks(value, (pos, assoc) => mapping.mapPos(pos, assoc)),
});

/**
 * Whether text typed at a chunk's end belongs to it: not when the chunk ends with a line break,
 * since that end is the start of the next line.
 */
const endsOpen = (doc: Text, c: ResultChunk) => c.from === c.to || doc.sliceString(c.to - 1, c.to) !== "\n";

/** The chunks after typing in the result. */
const mapTyped = (chunks: ResultChunk[], doc: Text, changes: ChangeSet) =>
  chunks.map((c) => ({ ...c, from: changes.mapPos(c.from, -1), to: changes.mapPos(c.to, endsOpen(doc, c) ? 1 : -1) }));

export const chunkField = StateField.define<ResultChunk[]>({
  create: () => [],
  update(value, tr) {
    for (const e of tr.effects) if (e.is(setChunks)) return e.value;
    return tr.docChanged ? mapTyped(value, tr.startState.doc, tr.changes) : value;
  },
});

// Undoing an arrow click or an edit brings the chunk back with the text.
const undoChunks = invertedEffects.of((tr) => (tr.effects.some((e) => e.is(setChunks)) ? [setChunks.of(tr.startState.field(chunkField))] : []));

// Typing in or right at a chunk marks it as edited.
const markEdited = EditorState.transactionExtender.of((tr) => {
  if (!tr.docChanged || tr.isUserEvent("input.merge") || tr.isUserEvent("undo") || tr.isUserEvent("redo")) return null;
  if (tr.effects.some((e) => e.is(setChunks))) return null;
  const doc = tr.startState.doc;
  const before = tr.startState.field(chunkField);
  const touched = new Set<number>();
  tr.changes.iterChangedRanges((fromA, toA) => {
    before.forEach((c, i) => {
      if (c.edited) return;
      const inside = fromA === toA ? c.from <= fromA && (fromA < c.to || (fromA === c.to && endsOpen(doc, c))) : fromA < c.to && toA > c.from;
      if (inside) touched.add(i);
    });
  });
  if (touched.size === 0) return null;
  const next = mapTyped(before, doc, tr.changes).map((c, i) => (touched.has(i) ? { ...c, edited: true } : c));
  return { effects: setChunks.of(next) };
});

/** The result before anything is decided: the base, with non-conflicting changes taken in when `autoApply`. */
export function initialResult(texts: MergeTexts, chunks: MergeChunk[], autoApply: boolean): { doc: string; chunks: ResultChunk[] } {
  let doc = "";
  let line = 0;
  const out: ResultChunk[] = [];
  for (const c of chunks) {
    doc += texts.base.slice(line, c.base.from).join("");
    const from = doc.length;
    let ours: SideState = c.oursChanged ? "open" : "none";
    let theirs: SideState = c.theirsChanged ? "open" : "none";
    let text = rangeText(texts.base, c.base);
    if (autoApply && !c.conflict) {
      if (ours === "open") {
        text = rangeText(texts.ours, c.ours);
        ours = "applied";
      } else if (theirs === "open") {
        text = rangeText(texts.theirs, c.theirs);
        theirs = "applied";
      }
    }
    doc += text;
    out.push({ from, to: doc.length, ours, theirs });
    line = c.base.to;
  }
  doc += texts.base.slice(line).join("");
  return { doc, chunks: out };
}

export type ChunkAction = { index: number; side: Side; ignore?: boolean };

/**
 * The transaction for some arrow clicks. The first side taken replaces the chunk,
 * the second one goes after it, so both can be kept.
 */
export function resolveChunks(state: EditorState, texts: MergeTexts, meta: MergeChunk[], actions: ChunkAction[]): TransactionSpec | null {
  const next = state.field(chunkField).map((c) => ({ ...c }));
  const changes: { from: number; to?: number; insert: string }[] = [];
  let touched = false;
  for (const a of actions) {
    const c = next[a.index];
    if (!c || c[a.side] !== "open") continue;
    touched = true;
    if (a.ignore) {
      c[a.side] = "ignored";
      continue;
    }
    const text = rangeText(texts[a.side], meta[a.index][a.side]);
    const other = a.side === "ours" ? "theirs" : "ours";
    // Next to a side already taken or to typed text, the change is added instead of replacing it.
    if (c[other] === "applied" || c.edited) {
      const existing = state.doc.sliceString(c.from, c.to);
      changes.push({ from: c.to, insert: existing && text && !existing.endsWith("\n") ? `\n${text}` : text });
    } else changes.push({ from: c.from, to: c.to, insert: text });
    c[a.side] = "applied";
  }
  if (!touched) return null;
  const set = state.changes(changes);
  return { changes: set, effects: setChunks.of(mapChunks(next, (pos, assoc) => set.mapPos(pos, assoc))), userEvent: "input.merge" };
}

/** Kind of a chunk for its color: what the open (or applied) side did. */
export function kindOf(meta: MergeChunk, side?: Side): string {
  if (meta.conflict) return "conflict";
  return changeKind(meta, side ?? (meta.oursChanged ? "ours" : "theirs"));
}

/** A class for one line: its start and the class names. */
type LineStyle = [number, string];

/** Line classes for `[from, to)`; an empty range gets a thin line where its text would go. */
function markLines(doc: Text, from: number, to: number, cls: string, out: LineStyle[]) {
  if (from >= to) {
    const line = doc.lineAt(Math.min(from, doc.length));
    out.push([line.from, `${cls} ${from > line.from ? "cm-merge-gap-after" : "cm-merge-gap"}`]);
    return;
  }
  const first = doc.lineAt(from).number;
  const last = doc.lineAt(Math.max(from, to - 1)).number;
  for (let n = first; n <= last; n++) {
    const edge = `${n === first ? " cm-merge-first" : ""}${n === last ? " cm-merge-last" : ""}`;
    out.push([doc.line(n).from, cls + edge]);
  }
}

const lineDeco = new Map<string, Decoration>();
const gutterClass = new Map<string, GutterMarker>();
class LineClassMarker extends GutterMarker {
  constructor(readonly elementClass: string) {
    super();
  }
}

/** Colors the chunk lines in the text and the gutters alike, so a chunk reads as one band. */
function lineStyles(compute: (state: EditorState) => LineStyle[]): Extension {
  const styles = StateField.define<LineStyle[]>({
    create: compute,
    update: (value, tr) => (tr.docChanged || tr.startState.field(chunkField) !== tr.state.field(chunkField) ? compute(tr.state) : value),
  });
  const decoration = (cls: string) => {
    let d = lineDeco.get(cls);
    if (!d) lineDeco.set(cls, (d = Decoration.line({ class: cls })));
    return d;
  };
  const marker = (cls: string) => {
    let m = gutterClass.get(cls);
    if (!m) gutterClass.set(cls, (m = new LineClassMarker(cls)));
    return m;
  };
  return [
    styles,
    EditorView.decorations.from(styles, (list) => Decoration.set(list.map(([pos, cls]) => decoration(cls).range(pos)), true)),
    gutterLineClass.from(styles, (list) => RangeSet.of(list.map(([pos, cls]) => marker(cls).range(pos)), true)),
  ];
}

/** Start of 0-based line `n`, or the document's end past the last line. */
export const lineStart = (doc: Text, n: number) => (n < doc.lines ? doc.line(n + 1).from : doc.length);

class ActionMarker extends GutterMarker {
  constructor(
    readonly index: number,
    readonly side: Side,
    readonly handler: ChunkHandler,
  ) {
    super();
  }
  eq(other: ActionMarker) {
    return other.index === this.index && other.side === this.side;
  }
  toDOM() {
    const wrap = document.createElement("span");
    wrap.className = `cm-merge-actions ${this.side}`;
    const button = (text: string, title: string, ignore: boolean) => {
      const b = document.createElement("span");
      b.className = ignore ? "cm-merge-ignore" : "cm-merge-apply";
      b.textContent = text;
      b.title = title;
      b.onmousedown = (e) => {
        e.preventDefault();
        e.stopPropagation();
        this.handler.current(this.index, this.side, ignore);
      };
      return b;
    };
    const apply = button(this.side === "ours" ? "»" : "«", this.side === "ours" ? "Accept the change from the left" : "Accept the change from the right", false);
    const ignore = button("×", "Ignore this change", true);
    if (this.side === "ours") wrap.append(apply, ignore);
    else wrap.append(ignore, apply);
    return wrap;
  }
}

function actionGutter(side: Side, handler: ChunkHandler, field: StateField<ResultChunk[]>, startOf: (state: EditorState, index: number, c: ResultChunk) => number) {
  const markers = StateField.define<RangeSet<GutterMarker>>({
    create: (state) => build(state),
    update: (value, tr) => (tr.docChanged || tr.startState.field(field) !== tr.state.field(field) ? build(tr.state) : value),
  });
  function build(state: EditorState) {
    const ranges: Range<GutterMarker>[] = [];
    state.field(field).forEach((c, i) => {
      if (c[side] !== "open") return;
      const pos = state.doc.lineAt(Math.min(startOf(state, i, c), state.doc.length)).from;
      ranges.push(new ActionMarker(i, side, handler).range(pos));
    });
    return RangeSet.of(ranges, true);
  }
  return [
    markers,
    gutter({
      class: `cm-merge-gutter ${side}`,
      markers: (v) => v.state.field(markers),
      lineMarkerChange: (u) => u.startState.field(field) !== u.state.field(field),
    }),
  ];
}

/** The editable middle pane, with the arrows for the left side in its gutter. */
export function resultExtensions(meta: MergeChunk[], initial: ResultChunk[], handler: ChunkHandler): Extension {
  const decorations = lineStyles((state) => {
    const out: LineStyle[] = [];
    state.field(chunkField).forEach((c, i) => {
      const side = c.ours === "applied" ? "ours" : c.theirs === "applied" ? "theirs" : undefined;
      markLines(state.doc, c.from, c.to, `cm-merge-chunk cm-merge-${kindOf(meta[i], side)}${isResolved(c) ? " cm-merge-resolved" : ""}`, out);
    });
    return out;
  });
  return [chunkField.init(() => initial), undoChunks, markEdited, decorations, actionGutter("ours", handler, chunkField, (_s, _i, c) => c.from)];
}

/** A read-only side pane; it follows the result's chunk states. The right one carries its arrows. */
export function sideExtensions(side: Side, meta: MergeChunk[], initial: ResultChunk[], handler: ChunkHandler): Extension {
  const decorations = lineStyles((state) => {
    const out: LineStyle[] = [];
    state.field(chunkField).forEach((c, i) => {
      const m = meta[i];
      if (!(side === "ours" ? m.oursChanged : m.theirsChanged)) return;
      const r = m[side];
      const mark = c[side] === "ignored" ? " cm-merge-resolved cm-merge-ignored" : c[side] !== "open" ? " cm-merge-resolved" : "";
      markLines(state.doc, lineStart(state.doc, r.from), lineStart(state.doc, r.to), `cm-merge-chunk cm-merge-${kindOf(m, side)}${mark}`, out);
    });
    return out;
  });
  const extensions: Extension[] = [chunkField.init(() => initial), decorations];
  if (side === "theirs") extensions.unshift(actionGutter("theirs", handler, chunkField, (state, i) => lineStart(state.doc, meta[i].theirs.from)));
  return extensions;
}

/** Character offset in a side pane where chunk `i` starts. */
export const sideStart = (view: EditorView, meta: MergeChunk, side: Side) => lineStart(view.state.doc, meta[side].from);
