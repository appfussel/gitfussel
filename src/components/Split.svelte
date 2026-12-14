<script lang="ts">
  import type { Snippet } from "svelte";

  /**
   * Two panes with a draggable divider. One pane has a size in pixels (remembered under `id`),
   * the other takes the rest: the first pane by default, the second with `sizeSecond`.
   */
  let {
    id,
    dir,
    initial,
    min = 120,
    max = 4000,
    sizeSecond = false,
    class: className,
    first,
    second,
  }: {
    id: string;
    dir: "row" | "column";
    initial: number;
    min?: number;
    max?: number;
    sizeSecond?: boolean;
    class?: string;
    first: Snippet;
    second: Snippet;
  } = $props();

  const storageKey = $derived(`split:${id}`);
  const storedSize = () => {
    const stored = Number(localStorage.getItem(storageKey));
    return Number.isFinite(stored) && stored > 0 ? stored : initial;
  };
  let size = $state(storedSize());
  let container: HTMLDivElement;

  function onPointerDown(e: PointerEvent) {
    e.preventDefault();
    const handle = e.currentTarget as HTMLDivElement;
    handle.setPointerCapture(e.pointerId);
    const rect = container.getBoundingClientRect();
    const total = dir === "row" ? rect.width : rect.height;
    const start = dir === "row" ? rect.left : rect.top;
    document.body.classList.add(dir === "row" ? "resizing-col" : "resizing-row");
    const move = (ev: PointerEvent) => {
      const pos = (dir === "row" ? ev.clientX : ev.clientY) - start;
      const wanted = sizeSecond ? total - pos : pos;
      // Leave the other pane at least `min` too.
      size = Math.round(Math.max(min, Math.min(max, total - min, wanted)));
    };
    const up = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
      handle.removeEventListener("pointercancel", up);
      document.body.classList.remove("resizing-col", "resizing-row");
      localStorage.setItem(storageKey, String(size));
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
    handle.addEventListener("pointercancel", up);
  }

  const fixed = $derived(`flex: 0 0 ${size}px; ${dir === "row" ? "width" : "height"}: ${size}px`);
</script>

<div bind:this={container} class="split-pane split-{dir}{className ? ` ${className}` : ''}">
  <div class="pane split-child" style={sizeSecond ? undefined : fixed}>{@render first()}</div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="split-handle"
    role="separator"
    aria-orientation={dir === "row" ? "vertical" : "horizontal"}
    onpointerdown={onPointerDown}
    ondblclick={() => {
      size = initial;
      localStorage.removeItem(storageKey);
    }}
  ></div>
  <div class="pane split-child" style={sizeSecond ? fixed : undefined}>{@render second()}</div>
</div>
