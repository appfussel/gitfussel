<script lang="ts">
  import Modal from "uifussel/components/Modal.svelte";
  import type { RepoInfo } from "../lib/api";

  let { repo, onTrust, onCancel }: { repo: RepoInfo; onTrust: () => void; onCancel: () => void } = $props();
</script>

<div class="welcome">
  <Modal title="Trust this repository?" onClose={onCancel}>
    <p>
      <strong>{repo.root}</strong>
    </p>
    <p class="dialog-text">
      A repository can run code through its Git configuration and hooks (filters, fsmonitor, pre-commit…). Only trust repositories whose contents you
      know.
    </p>
    {#snippet footer()}
      <button onclick={onCancel}>Don't open</button>
      <button class="primary" onclick={onTrust}>Trust and open</button>
    {/snippet}
  </Modal>
</div>
