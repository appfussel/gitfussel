<script lang="ts">
  import { app } from "../lib/app.svelte";
</script>

<div class="toasts">
  {#each app.toasts as t (t.id)}
    <div class="toast {t.kind}">
      <span class="toast-text">{t.text}</span>
      {#each t.actions as a (a.label)}
        <button
          class="link"
          onclick={() => {
            app.dismiss(t.id);
            a.run();
          }}
        >
          {a.label}
        </button>
      {/each}
      <button class="icon" onclick={() => app.dismiss(t.id)} aria-label="Dismiss">×</button>
    </div>
  {/each}
</div>
