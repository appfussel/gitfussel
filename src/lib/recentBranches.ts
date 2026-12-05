const MAX = 5;
const key = (repo: string) => `recentBranches:${repo}`;

/** Branches checked out in gitfussel, newest first. */
export function recentBranches(repo: string): string[] {
  try {
    const value = JSON.parse(localStorage.getItem(key(repo)) ?? "[]");
    return Array.isArray(value) ? value.filter((v) => typeof v === "string") : [];
  } catch {
    return [];
  }
}

export function rememberBranch(repo: string, branch: string) {
  const list = [branch, ...recentBranches(repo).filter((b) => b !== branch)].slice(0, MAX);
  localStorage.setItem(key(repo), JSON.stringify(list));
}
