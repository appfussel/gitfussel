import { diff } from "@codemirror/merge";
import { normalizeEol, splitLines } from "./hunks";

/** Lines `[from, to)`, 0-based. */
export type LineRange = { from: number; to: number };

/** One place where yours, theirs or both changed the base. */
export type MergeChunk = {
  base: LineRange;
  ours: LineRange;
  theirs: LineRange;
  oursChanged: boolean;
  theirsChanged: boolean;
  /** Both sides changed it differently. */
  conflict: boolean;
};

type Hunk = { from: number; to: number; sideFrom: number; sideTo: number };

/** Line-level diff: every distinct line becomes one character, so a character diff is a line diff. */
function lineHunks(a: string[], b: string[]): Hunk[] {
  const codes = new Map<string, string>();
  let next = 0x100;
  const encode = (lines: string[]) =>
    lines
      .map((l) => {
        let c = codes.get(l);
        if (c === undefined) {
          // Stay in the Basic Multilingual Plane and away from surrogates, so one line is one UTF-16 unit.
          if (next === 0xd800) next = 0xe000;
          if (next > 0xfffd) throw new Error("too many distinct lines");
          c = String.fromCharCode(next++);
          codes.set(l, c);
        }
        return c;
      })
      .join("");
  try {
    return diff(encode(a), encode(b)).map((c) => ({ from: c.fromA, to: c.toA, sideFrom: c.fromB, sideTo: c.toB }));
  } catch {
    return a.join("") === b.join("") ? [] : [{ from: 0, to: a.length, sideFrom: 0, sideTo: b.length }];
  }
}

export type MergeTexts = { base: string[]; ours: string[]; theirs: string[] };

/** Splits the three versions into lines with their line breaks, as `\n`. */
export function mergeTexts(base: string, ours: string, theirs: string): MergeTexts {
  return { base: splitLines(normalizeEol(base)), ours: splitLines(normalizeEol(ours)), theirs: splitLines(normalizeEol(theirs)) };
}

/**
 * Three-way comparison as a merge tool shows it: changes of either side against the base,
 * grouped where they overlap or touch. Touching changes count as a conflict, as in git.
 */
export function mergeChunks({ base, ours, theirs }: MergeTexts): MergeChunk[] {
  const sides = [lineHunks(base, ours), lineHunks(base, theirs)];
  const all = [...sides[0].map((h) => ({ h, side: 0 })), ...sides[1].map((h) => ({ h, side: 1 }))].sort((x, y) => x.h.from - y.h.from || x.h.to - y.h.to);

  const groups: { from: number; to: number; hunks: { h: Hunk; side: number }[] }[] = [];
  for (const item of all) {
    const last = groups[groups.length - 1];
    if (last && item.h.from <= last.to) {
      last.to = Math.max(last.to, item.h.to);
      last.hunks.push(item);
    } else groups.push({ from: item.h.from, to: item.h.to, hunks: [item] });
  }

  // Line offset of each side before a base position, from the hunks fully before it.
  const deltaBefore = (side: number, pos: number, skip: Set<Hunk>) =>
    sides[side].filter((h) => h.to <= pos && !skip.has(h)).reduce((d, h) => d + (h.sideTo - h.sideFrom) - (h.to - h.from), 0);

  return groups.map((g) => {
    const inGroup = new Set(g.hunks.map((x) => x.h));
    const range = (side: number): LineRange => {
      const own = g.hunks.filter((x) => x.side === side).map((x) => x.h);
      const before = deltaBefore(side, g.from, inGroup);
      const inside = own.reduce((d, h) => d + (h.sideTo - h.sideFrom) - (h.to - h.from), 0);
      return { from: g.from + before, to: g.to + before + inside };
    };
    const oursRange = range(0);
    const theirsRange = range(1);
    let oursChanged = g.hunks.some((x) => x.side === 0);
    let theirsChanged = g.hunks.some((x) => x.side === 1);
    const text = (lines: string[], r: LineRange) => lines.slice(r.from, r.to).join("");
    let conflict = oursChanged && theirsChanged;
    if (conflict && text(ours, oursRange) === text(theirs, theirsRange)) {
      // The same change on both sides: nothing to decide, it counts once.
      conflict = false;
      theirsChanged = false;
    }
    if (!oursChanged && !theirsChanged) oursChanged = true;
    return { base: { from: g.from, to: g.to }, ours: oursRange, theirs: theirsRange, oursChanged, theirsChanged, conflict };
  });
}

export const rangeText = (lines: string[], r: LineRange) => lines.slice(r.from, r.to).join("");

/** Kind of change one side made in a chunk, for its color. */
export function changeKind(chunk: MergeChunk, side: "ours" | "theirs"): "conflict" | "inserted" | "deleted" | "modified" {
  if (chunk.conflict) return "conflict";
  const r = chunk[side];
  if (chunk.base.from === chunk.base.to) return "inserted";
  if (r.from === r.to) return "deleted";
  return "modified";
}
