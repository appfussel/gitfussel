<script lang="ts" module>
  export type ImageDiffMode = "split" | "slider";

  const IMAGE = /\.(png|jpe?g|gif|webp|avif|bmp|ico|svg)$/i;
  export const isImage = (path: string) => IMAGE.test(path);

  /** Size of the file behind a base64 data URL. */
  function fileSize(src: string): string {
    const data = src.slice(src.indexOf(",") + 1);
    const bytes = Math.floor((data.length * 3) / 4) - (data.endsWith("==") ? 2 : data.endsWith("=") ? 1 : 0);
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  }
</script>

<script lang="ts">
  /** The old and the new version of a picture: next to each other, or one over the other with a slider between. */
  let {
    before,
    after,
    beforeLabel,
    afterLabel,
    mode,
  }: { before: string | null; after: string | null; beforeLabel: string; afterLabel: string; mode: ImageDiffMode } = $props();

  type Info = { width: number; height: number } | "broken";
  let infos = $state<{ before?: Info; after?: Info }>({});
  /** Where the slider is, in percent from the left. */
  let split = $state(50);
  let dragging = $state(false);
  let stage = $state<HTMLDivElement>();

  $effect(() => {
    void before;
    void after;
    infos = {};
  });

  const both = $derived(!!before && !!after);
  const shownMode = $derived(both ? mode : "split");

  const measure = (side: "before" | "after", e: Event) => {
    const img = e.currentTarget as HTMLImageElement;
    infos = { ...infos, [side]: { width: img.naturalWidth, height: img.naturalHeight } };
  };

  const describe = (src: string, info: Info | undefined) =>
    info === "broken" ? "Cannot show this picture" : `${info ? `${info.width} × ${info.height} · ` : ""}${fileSize(src)}`;

  const moveTo = (e: PointerEvent) => {
    if (!stage) return;
    const rect = stage.getBoundingClientRect();
    split = Math.min(100, Math.max(0, ((e.clientX - rect.left) / rect.width) * 100));
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const step = e.shiftKey ? 10 : 2;
    if (e.key === "ArrowLeft") split = Math.max(0, split - step);
    else if (e.key === "ArrowRight") split = Math.min(100, split + step);
    else return;
    e.preventDefault();
  };
</script>

{#snippet picture(side: "before" | "after", src: string | null, label: string)}
  <figure class="image-side">
    <figcaption>
      <span class="image-label {side}">{label}</span>
      {#if src}<span class="muted">{describe(src, infos[side])}</span>{/if}
    </figcaption>
    <div class="image-frame">
      {#if src}
        <img {src} alt={label} onload={(e) => measure(side, e)} onerror={() => (infos = { ...infos, [side]: "broken" })} />
      {:else}
        <span class="image-none">{side === "before" ? "New file" : "Deleted"}</span>
      {/if}
    </div>
  </figure>
{/snippet}

<div class="pane image-diff">
  {#if shownMode === "split"}
    <div class="image-split">
      {@render picture("before", before, beforeLabel)}
      {@render picture("after", after, afterLabel)}
    </div>
  {:else if before && after}
    <div class="image-slider-head">
      <span><span class="image-label before">{beforeLabel}</span> <span class="muted">{describe(before, infos.before)}</span></span>
      <span><span class="muted">{describe(after, infos.after)}</span> <span class="image-label after">{afterLabel}</span></span>
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class="image-stage"
      class:dragging
      bind:this={stage}
      tabindex="0"
      role="slider"
      aria-label="Old and new picture"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(split)}
      onpointerdown={(e) => {
        dragging = true;
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
        moveTo(e);
      }}
      onpointermove={(e) => dragging && moveTo(e)}
      onpointerup={() => (dragging = false)}
      onpointercancel={() => (dragging = false)}
      onkeydown={onKeyDown}
    >
      <div class="image-layer">
        <img src={after} alt={afterLabel} draggable="false" onload={(e) => measure("after", e)} />
      </div>
      <div class="image-layer" style:clip-path="inset(0 {100 - split}% 0 0)">
        <img src={before} alt={beforeLabel} draggable="false" onload={(e) => measure("before", e)} />
      </div>
      <div class="image-handle" style:left="{split}%"><span></span></div>
    </div>
  {/if}
</div>
