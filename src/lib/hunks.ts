import { Change, presentableDiff } from "@codemirror/merge";
import type { LineHunk, PartialCommitFile } from "./api";

/** Line endings as the backend compares texts: `\r\n` and `\r` become `\n`. */
export function normalizeEol(text: string): string {
  return text.includes("\r") ? text.replace(/\r\n?/g, "\n") : text;
}

/** Lines keeping their `\n` (the last one may lack it), like Rust's `split_inclusive`. */
export function splitLines(text: string): string[] {
  return text.match(/[^\n]*\n|[^\n]+$/g) ?? [];
}

function lineStarts(text: string): number[] {
  const starts = [0];
  for (let i = text.indexOf("\n"); i >= 0; i = text.indexOf("\n", i + 1)) starts.push(i + 1);
  if (starts[starts.length - 1] !== text.length) starts.push(text.length);
  return starts;
}

/**
 * Diff changes for CodeMirror built from the backend's hunks, so the editor shows exactly
 * the blocks a partial commit refers to. Inside each hunk the changes are character-level.
 */
export function hunkChanges(a: string, b: string, hunks: LineHunk[]): Change[] {
  const startsA = lineStarts(a);
  const startsB = lineStarts(b);
  const at = (starts: number[], line: number) => starts[Math.min(line, starts.length - 1)];
  const changes: Change[] = [];
  for (const h of hunks) {
    const fromA = at(startsA, h.oldStart);
    const toA = at(startsA, h.oldStart + h.oldLines);
    const fromB = at(startsB, h.start);
    const toB = at(startsB, h.start + h.lines);
    const inner = presentableDiff(a.slice(fromA, toA), b.slice(fromB, toB));
    if (inner.length === 0) changes.push(new Change(fromA, toA, fromB, toB));
    for (const c of inner) changes.push(new Change(fromA + c.fromA, fromA + c.toA, fromB + c.fromB, fromB + c.toB));
  }
  return changes;
}

/** Which removed (old side) and added (new side) lines of a hunk go into the commit. */
export type HunkPick = { deletions: boolean[]; additions: boolean[] };

export type FileSelection = {
  hunks: LineHunk[];
  /** The current lines of each hunk, normalised; the backend checks them against the disk. */
  newTexts: string[];
  picks: HunkPick[];
};

export const pickAll = (h: LineHunk, on: boolean): HunkPick => ({
  deletions: Array(h.oldLines).fill(on),
  additions: Array(h.lines).fill(on),
});

const flags = (p: HunkPick) => [...p.deletions, ...p.additions];

export function pickState(p: HunkPick): "all" | "none" | "some" {
  const f = flags(p);
  if (f.every(Boolean)) return "all";
  if (!f.some(Boolean)) return "none";
  return "some";
}

export function selectionState(s: FileSelection): "all" | "none" | "some" {
  const states = s.picks.map(pickState);
  if (states.every((x) => x === "all")) return "all";
  if (states.every((x) => x === "none")) return "none";
  return "some";
}

export function newTexts(current: string, hunks: LineHunk[]): string[] {
  const lines = splitLines(normalizeEol(current));
  return hunks.map((h) => lines.slice(h.start, h.start + h.lines).join(""));
}

const signature = (h: LineHunk, newText: string) => `${h.oldText}\u0000${newText}`;

/**
 * A selection for freshly loaded hunks: choices on hunks that are still the same are kept,
 * new hunks follow `included`.
 */
export function freshSelection(hunks: LineHunk[], texts: string[], included: boolean, previous?: FileSelection): FileSelection {
  const kept = new Map<string, HunkPick>();
  previous?.hunks.forEach((h, i) => kept.set(signature(h, previous.newTexts[i]), previous.picks[i]));
  const picks = hunks.map((h, i) => kept.get(signature(h, texts[i])) ?? pickAll(h, included));
  return { hunks, newTexts: texts, picks };
}

export function sameHunks(a: FileSelection, hunks: LineHunk[], texts: string[]): boolean {
  return a.hunks.length === hunks.length && a.hunks.every((h, i) => signature(h, a.newTexts[i]) === signature(hunks[i], texts[i]));
}

/** The partial commit entry for a file with some of its changes picked. */
export function partialCommit(path: string, s: FileSelection): PartialCommitFile {
  const file: PartialCommitFile = { path, hunks: [], lineHunks: [] };
  s.hunks.forEach((h, i) => {
    const range = { start: h.start, lines: h.lines, oldStart: h.oldStart, oldLines: h.oldLines };
    const p = s.picks[i];
    const state = pickState(p);
    if (state === "all") file.hunks.push(range);
    else if (state === "some") {
      const offsets = (f: boolean[]) => f.flatMap((on, n) => (on ? [n] : []));
      file.lineHunks!.push({ range, oldText: h.oldText, newText: s.newTexts[i], deletions: offsets(p.deletions), additions: offsets(p.additions) });
    }
  });
  return file;
}

/** `current` (as on disk) with one hunk rolled back to its HEAD text, keeping the file's line endings. */
export function revertHunk(current: string, h: LineHunk): string {
  const lines = current.match(/[^\r\n]*(?:\r\n|\r|\n)|[^\r\n]+$/g) ?? [];
  const eol = current.includes("\r\n") ? "\r\n" : current.includes("\r") ? "\r" : "\n";
  const old = splitLines(h.oldText).map((l) => (l.endsWith("\n") ? l.slice(0, -1) + eol : l));
  // oldText comes from HEAD, so its last line lacks a line break exactly when HEAD's file did.
  const before = lines.slice(0, h.start);
  const after = lines.slice(h.start + h.lines);
  return [...before, ...old, ...after].join("");
}
