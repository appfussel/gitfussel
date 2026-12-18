<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { popupOpened } from "uifussel/lib/popup";

  /** A small menu below its button; closes on a click elsewhere or Escape. */
  let { onClose, children, align = "left" }: { onClose: () => void; children: Snippet; align?: "left" | "right" } = $props();

  let ref = $state<HTMLUListElement>();
  /** Fixed to the window below the button, so a pane with hidden overflow does not cut it off. */
  let place = $state<{ top: number; left?: number; right?: number } | null>(null);

  onMount(() => popupOpened(() => onClose()));

  $effect(() => {
    const button = ref?.parentElement?.getBoundingClientRect();
    if (!button) return;
    place =
      align === "right"
        ? { top: button.bottom + 4, right: Math.max(4, window.innerWidth - button.right) }
        : { top: button.bottom + 4, left: Math.max(4, Math.min(button.left, window.innerWidth - (ref?.offsetWidth ?? 230) - 4)) };
  });
</script>

<svelte:window onmousedown={(e) => ref?.parentElement?.contains(e.target as Node) || onClose()} onkeydown={(e) => e.key === "Escape" && onClose()} />

<ul
  class="popup menu view-menu"
  bind:this={ref}
  style:top={place ? `${place.top}px` : null}
  style:left={place?.left !== undefined ? `${place.left}px` : null}
  style:right={place?.right !== undefined ? `${place.right}px` : null}
  style:max-height={place ? `${window.innerHeight - place.top - 8}px` : null}
  style:visibility={place ? null : "hidden"}
>
  {@render children()}
</ul>
