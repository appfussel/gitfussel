/**
 * Keeps the horizontal scroll position of the given scrollers together while `enabled` says so.
 * Returns the function that stops it.
 */
export function syncScrollLeft(scrollers: HTMLElement[], enabled: () => boolean = () => true): () => void {
  // Scrollers moved from here; their own scroll event is ours and not passed on again.
  const moved = new Set<HTMLElement>();
  const offs = scrollers.map((source) => {
    const listener = () => {
      if (moved.delete(source) || !enabled()) return;
      for (const target of scrollers) {
        if (target === source) continue;
        const before = target.scrollLeft;
        target.scrollLeft = source.scrollLeft;
        if (target.scrollLeft !== before) moved.add(target);
      }
    };
    source.addEventListener("scroll", listener, { passive: true });
    return () => source.removeEventListener("scroll", listener);
  });
  return () => offs.forEach((off) => off());
}
