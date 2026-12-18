<script lang="ts">
  import Modal from "uifussel/components/Modal.svelte";
  import { api, onAppEvent } from "../lib/api";

  type Prompt = { id: number; prompt: string; secret: boolean };

  let queue = $state<Prompt[]>([]);
  let answer = $state("");

  $effect(() =>
    onAppEvent((e) => {
      if (e.type === "askpass") queue = [...queue, { id: e.id, prompt: e.prompt, secret: e.secret }];
    }),
  );

  const current = $derived(queue[0]);

  const reply = (value: string | null) => {
    api.askpassAnswer(current.id, value);
    queue = queue.slice(1);
    answer = "";
  };
</script>

{#if current}
  <Modal title="Authentication" onClose={() => reply(null)}>
    <form
      class="form"
      onsubmit={(e) => {
        e.preventDefault();
        reply(answer);
      }}
    >
      <label>
        <span class="askpass-prompt">{current.prompt}</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input autofocus type={current.secret ? "password" : "text"} bind:value={answer} />
      </label>
    </form>
    {#snippet footer()}
      <button onclick={() => reply(null)}>Cancel</button>
      <button class="primary" onclick={() => reply(answer)}>OK</button>
    {/snippet}
  </Modal>
{/if}
