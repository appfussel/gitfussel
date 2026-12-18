<script lang="ts">
  import { untrack } from "svelte";
  import Modal from "uifussel/components/Modal.svelte";
  import RepoStyleEditor from "../components/RepoStyleEditor.svelte";
  import type { RepoStyle } from "../lib/api";
  import { app } from "../lib/app.svelte";

  /** Picture, avatar background and toolbar color of a repository that is not open. */
  let { root, name, onClose }: { root: string; name: string; onClose: () => void } = $props();

  const saved = untrack(() => app.styleOf(root));
  let style = $state<RepoStyle>({ image: saved?.image ?? "", background: saved?.background ?? "", color: saved?.color ?? "" });

  const save = async () => {
    await app.setStyle(root, style);
    onClose();
  };
</script>

<Modal title="Customize Project" {onClose}>
  <RepoStyleEditor {root} {name} {style} onChange={(s) => (style = s)} />
  {#snippet footer()}
    <button onclick={() => (style = { image: "", background: "", color: "" })} disabled={!style.image && !style.background && !style.color}>Reset</button>
    <span class="spacer"></span>
    <button onclick={onClose}>Cancel</button>
    <button class="primary" onclick={save}>Save</button>
  {/snippet}
</Modal>
