import type { Commit } from "./api";

export type GraphRow = {
  /** Lane of the commit's node. */
  lane: number;
  /** Lines in the upper half: from lane `from` at the top edge to lane `to` at the middle. */
  top: { from: number; to: number; color: number }[];
  /** Lines in the lower half: from lane `from` at the middle to lane `to` at the bottom edge. */
  bottom: { from: number; to: number; color: number }[];
  width: number;
  color: number;
};

/**
 * Assigns lanes to commits listed children before parents. Each lane waits for one commit
 * id; a commit takes the first lane waiting for it and hands it to its first parent.
 */
export function layoutGraph(commits: Commit[]): GraphRow[] {
  let lanes: (string | null)[] = [];
  let colors: number[] = [];
  let nextColor = 0;
  const rows: GraphRow[] = [];

  for (const commit of commits) {
    const parents = commit.graphParents ?? commit.parents;
    let lane = lanes.indexOf(commit.id);
    if (lane < 0) {
      lane = lanes.indexOf(null);
      if (lane < 0) lane = lanes.length;
      lanes[lane] = commit.id;
      colors[lane] = nextColor++;
    }
    const color = colors[lane];
    const before = lanes.slice();
    const beforeColors = colors.slice();

    // Lanes that also waited for this commit end here.
    const top: GraphRow["top"] = [];
    before.forEach((id, i) => {
      if (id === null) return;
      if (id === commit.id) top.push({ from: i, to: lane, color: beforeColors[i] });
      else top.push({ from: i, to: i, color: beforeColors[i] });
    });

    const after = before.map((id) => (id === commit.id ? null : id));
    const afterColors = beforeColors.slice();
    parents.forEach((parent, p) => {
      if (after.includes(parent)) return;
      if (p === 0) {
        after[lane] = parent;
        afterColors[lane] = color;
      } else {
        let free = after.indexOf(null);
        if (free < 0) free = after.length;
        after[free] = parent;
        afterColors[free] = nextColor++;
      }
    });

    const bottom: GraphRow["bottom"] = [];
    after.forEach((id, i) => {
      if (id === null) return;
      const passing = before[i] === id;
      if (passing) bottom.push({ from: i, to: i, color: afterColors[i] });
      if (parents.includes(id)) bottom.push({ from: lane, to: i, color: passing ? color : afterColors[i] });
    });

    while (after.length && after[after.length - 1] === null) after.pop();
    lanes = after;
    colors = afterColors.slice(0, after.length);
    const width = Math.max(before.length, after.length, lane + 1);
    rows.push({ lane, top, bottom, width, color });
  }
  return rows;
}

export const LANE_COLORS = ["blue", "peach", "green", "mauve", "yellow", "teal", "red", "lavender", "pink", "sky"].map((c) => `var(--ctp-${c})`);
