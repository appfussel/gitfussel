/** Rows picked in a list: Ctrl+click adds or removes one, Shift+click picks every row from the last one clicked. */
export class Picks {
  /** Empty while only the focused row is selected. */
  keys = $state.raw<Set<string>>(new Set());
  #anchor: string | null = null;

  /** Handles a click on `key`; `order` is the keys of the shown rows. True when `key` becomes the focused row. */
  click(e: MouseEvent, key: string, order: string[], focused: string | null): boolean {
    const from = this.#anchor ?? focused;
    if (e.shiftKey && from) {
      const a = order.indexOf(from);
      const b = order.indexOf(key);
      if (a >= 0 && b >= 0) {
        this.keys = new Set(order.slice(Math.min(a, b), Math.max(a, b) + 1));
        return true;
      }
    }
    this.#anchor = key;
    if (!e.ctrlKey && !e.metaKey) {
      this.keys = new Set();
      return true;
    }
    const next = new Set(this.keys.size ? this.keys : focused ? [focused] : []);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    this.keys = next;
    return next.has(key);
  }

  /** Back to a single row, e.g. on a right click outside the picked rows or arrow keys. */
  clear(key: string | null = null) {
    this.keys = new Set();
    this.#anchor = key;
  }

  /** Picks every shown row (Ctrl+A). */
  all(order: string[]) {
    this.keys = new Set(order);
  }

  /** Whether the row is shown as selected. */
  shows(key: string, focused: string | null): boolean {
    return this.keys.size ? this.keys.has(key) : key === focused;
  }

  /** The picked keys in list order, or the focused one. */
  of(order: string[], focused: string | null): string[] {
    return this.keys.size ? order.filter((k) => this.keys.has(k)) : focused ? [focused] : [];
  }
}
