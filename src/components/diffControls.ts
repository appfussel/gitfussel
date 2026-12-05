import { RangeSetBuilder, StateEffect, StateField, type Extension } from "@codemirror/state";
import { Decoration, EditorView, gutter, GutterMarker, lineNumbers, type BlockInfo, type DecorationSet, type WidgetType } from "@codemirror/view";
import type { LineHunk } from "../lib/api";
import { pickState, type HunkPick } from "../lib/hunks";

export type DiffControls = {
  hunks: LineHunk[];
  /** Per hunk; absent when nothing can be picked (the file is committed as a whole). */
  picks?: HunkPick[];
  onToggleHunk: (hunk: number) => void;
  onToggleLine: (hunk: number, side: "a" | "b", offset: number) => void;
  /** Absent when changes cannot be rolled back here. */
  onRevert?: (hunk: number) => void;
};

/** Replaces the picks shown by an editor without rebuilding it. */
export const setPicks = StateEffect.define<HunkPick[] | undefined>();

const picksField = (initial: HunkPick[] | undefined) =>
  StateField.define<HunkPick[] | undefined>({
    create: () => initial,
    update: (value, tr) => tr.effects.reduce((v, e) => (e.is(setPicks) ? e.value : v), value),
  });

/** The 0-based line a hunk's controls sit on (the following line for pure insertions/deletions). */
function anchor(h: LineHunk, side: "a" | "b", lineCount: number): number {
  const line = side === "a" ? h.oldStart : h.start;
  return Math.min(line, lineCount - 1);
}

/** Lines a hunk has on one side; 0 for a pure insertion (side a) or deletion (side b). */
const size = (h: LineHunk, side: "a" | "b") => (side === "a" ? h.oldLines : h.lines);

/**
 * The hunk with no lines on this side that the merge view's gap widget stands for. The gap
 * sits before the line after the change, or after the last line at the end.
 */
function gapHunk(hunks: LineHunk[], side: "a" | "b", view: EditorView, widget: WidgetType, block: BlockInfo): number {
  // Only the merge view's spacers have a height; the "unchanged lines" bars do not.
  if (typeof (widget as { height?: unknown }).height !== "number") return -1;
  const line = view.state.doc.lineAt(block.from);
  const at = block.from === line.from ? line.number - 1 : line.number;
  return hunks.findIndex((h) => size(h, side) === 0 && (side === "a" ? h.oldStart : h.start) === at);
}

/** Hunk and offset of a 0-based line inside a hunk's changed lines on one side. */
function lineInHunk(hunks: LineHunk[], side: "a" | "b", line: number): [number, number] | null {
  for (let i = 0; i < hunks.length; i++) {
    const h = hunks[i];
    const start = side === "a" ? h.oldStart : h.start;
    const count = side === "a" ? h.oldLines : h.lines;
    if (line >= start && line < start + count) return [i, line - start];
  }
  return null;
}

class CheckMarker extends GutterMarker {
  constructor(readonly state: "all" | "none" | "some") {
    super();
  }
  eq(other: CheckMarker) {
    return other.state === this.state;
  }
  toDOM() {
    const box = document.createElement("span");
    box.className = `diff-check ${this.state}`;
    box.title = "Include in commit";
    return box;
  }
}

class RevertMarker extends GutterMarker {
  toDOM() {
    const arrow = document.createElement("span");
    arrow.className = "diff-revert";
    arrow.textContent = "»";
    arrow.title = "Roll back this change";
    return arrow;
  }
}
const revertMarker = new RevertMarker();

const excluded = Decoration.line({ class: "cm-excludedLine" });

/** Gutter controls and line exclusion for one side of the diff. */
export function diffControls(side: "a" | "b", controls: DiffControls): Extension {
  const field = picksField(controls.picks);
  const { hunks } = controls;
  const changed = (u: { transactions: readonly { effects: readonly StateEffect<unknown>[] }[] }) =>
    u.transactions.some((tr) => tr.effects.some((e) => e.is(setPicks)));
  // Hunks without lines on this side get their controls on the gap the merge view leaves for them.
  const hunkAt = (view: EditorView, pos: number): number => {
    const line = view.state.doc.lineAt(pos).number - 1;
    const count = view.state.doc.lines;
    return hunks.findIndex((h) => size(h, side) > 0 && anchor(h, side, count) === line);
  };
  /**
   * The hunk of the clicked gutter row: a line, or the gap of a hunk without lines here. Clicks
   * get the whole line block, gap included, so the row is picked by where the click was.
   */
  const hunkOf = (view: EditorView, block: BlockInfo, e: MouseEvent): number => {
    if (Array.isArray(block.type)) {
      const y = e.clientY - view.documentTop;
      block = block.type.find((b) => y >= b.top && y < b.bottom) ?? block;
    }
    return block.widget ? gapHunk(hunks, side, view, block.widget, block) : hunkAt(view, block.from);
  };

  const decorations = EditorView.decorations.compute([field], (state): DecorationSet => {
    const picks = state.field(field);
    const builder = new RangeSetBuilder<Decoration>();
    if (!picks) return builder.finish();
    hunks.forEach((h, i) => {
      const flags = side === "a" ? picks[i]?.deletions : picks[i]?.additions;
      const start = side === "a" ? h.oldStart : h.start;
      flags?.forEach((on, offset) => {
        const n = start + offset + 1;
        if (!on && n <= state.doc.lines) {
          const line = state.doc.line(n);
          builder.add(line.from, line.from, excluded);
        }
      });
    });
    return builder.finish();
  });

  const extensions: Extension[] = [field, decorations];

  if (side === "b") {
    extensions.push(
      gutter({
        class: "cm-commitGutter",
        lineMarker(view, line) {
          const picks = view.state.field(field);
          if (!picks) return null;
          const i = hunkAt(view, line.from);
          return i >= 0 && picks[i] ? new CheckMarker(pickState(picks[i])) : null;
        },
        widgetMarker(view, widget, block) {
          const picks = view.state.field(field);
          if (!picks) return null;
          const i = gapHunk(hunks, side, view, widget, block);
          return i >= 0 && picks[i] ? new CheckMarker(pickState(picks[i])) : null;
        },
        lineMarkerChange: changed,
        initialSpacer: () => new CheckMarker("none"),
        domEventHandlers: {
          mousedown(view, line, e) {
            if (!view.state.field(field)) return false;
            const i = hunkOf(view, line, e as MouseEvent);
            if (i < 0) return false;
            controls.onToggleHunk(i);
            return true;
          },
        },
      }),
    );
  }

  extensions.push(
    lineNumbers({
      domEventHandlers: {
        mousedown(view, line) {
          if (!view.state.field(field)) return false;
          const hit = lineInHunk(hunks, side, view.state.doc.lineAt(line.from).number - 1);
          if (!hit) return false;
          controls.onToggleLine(hit[0], side, hit[1]);
          return true;
        },
      },
    }),
  );

  if (side === "a" && controls.onRevert) {
    const revert = controls.onRevert;
    extensions.push(
      gutter({
        class: "cm-revertGutter",
        lineMarker: (view, line) => (hunkAt(view, line.from) >= 0 ? revertMarker : null),
        widgetMarker: (view, widget, block) => (gapHunk(hunks, side, view, widget, block) >= 0 ? revertMarker : null),
        initialSpacer: () => revertMarker,
        domEventHandlers: {
          mousedown(view, line, e) {
            const i = hunkOf(view, line, e as MouseEvent);
            if (i < 0) return false;
            revert(i);
            return true;
          },
        },
      }),
    );
  }
  return extensions;
}
