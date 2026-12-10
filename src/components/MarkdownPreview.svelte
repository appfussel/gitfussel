<script lang="ts" module>
  import DOMPurify from "dompurify";
  import { marked } from "marked";

  const MARKDOWN = /\.(md|markdown|mdown|mkd)$/i;
  export const isMarkdown = (path: string) => MARKDOWN.test(path);

  /** Markdown as HTML without scripts, event handlers or frames: the text comes from the repository. */
  function render(text: string): string {
    return DOMPurify.sanitize(marked.parse(text, { async: false, gfm: true }), { FORBID_TAGS: ["style", "form", "input", "button"] });
  }
</script>

<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";

  /** The old and the new version of a Markdown file, rendered next to each other. */
  let {
    before,
    after,
    beforeLabel,
    afterLabel,
  }: { before: string | null; after: string | null; beforeLabel: string; afterLabel: string } = $props();

  const old = $derived(before === null ? null : render(before));
  const current = $derived(after === null ? null : render(after));

  const panes: Partial<Record<"before" | "after", HTMLDivElement>> = {};
  /** The pane a scroll was set on, so its own scroll event does not move the other one back. */
  let following: HTMLDivElement | null = null;

  // Both sides scroll together, at the same share of their height.
  const onScroll = (e: Event) => {
    const from = e.currentTarget as HTMLDivElement;
    if (from === following) {
      following = null;
      return;
    }
    const to = from === panes.before ? panes.after : panes.before;
    if (!to) return;
    const share = from.scrollTop / Math.max(1, from.scrollHeight - from.clientHeight);
    const top = Math.round(share * (to.scrollHeight - to.clientHeight));
    if (Math.abs(to.scrollTop - top) < 1) return;
    following = to;
    to.scrollTop = top;
  };

  // Links open in the browser; the window itself never navigates away.
  const onClick = (e: MouseEvent) => {
    const link = (e.target as HTMLElement).closest("a");
    if (!link) return;
    e.preventDefault();
    const href = link.getAttribute("href") ?? "";
    if (/^https?:\/\//i.test(href)) openUrl(href);
    else if (href.startsWith("#")) link.ownerDocument.getElementById(decodeURIComponent(href.slice(1)))?.scrollIntoView();
  };
</script>

{#snippet side(kind: "before" | "after", html: string | null, label: string)}
  <section class="markdown-side">
    <header><span class="image-label {kind}">{label}</span></header>
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="markdown-body" bind:this={panes[kind]} onclick={onClick} onscroll={onScroll}>
      {#if html === null}
        <p class="image-none">{kind === "before" ? "New file" : "Deleted"}</p>
      {:else}
        {@html html}
      {/if}
    </div>
  </section>
{/snippet}

<div class="markdown-preview" class:single={old === null || current === null}>
  {#if old !== null}{@render side("before", old, beforeLabel)}{/if}
  {#if current !== null}{@render side("after", current, afterLabel)}{/if}
</div>
