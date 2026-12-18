<script lang="ts">
  import TextEditor from "../components/TextEditor.svelte";
  import Modal from "uifussel/components/Modal.svelte";
  import Split from "uifussel/components/Split.svelte";
  import { api, errorMessage, formatTime, logQuery, shortId, type BlameLine, type Commit } from "../lib/api";
  import { useRepo } from "../lib/repo.svelte";

  /** Read-only file viewer with an annotation gutter and the file's history. */
  let { path, revision, onClose }: { path: string; revision?: string; onClose: () => void } = $props();

  const repo = useRepo();
  const initialRevision = () => revision ?? null;
  let history = $state.raw<Commit[]>([]);
  let rev = $state<string | null>(initialRevision());
  let text = $state("");
  let blame = $state.raw<BlameLine[] | null>(null);
  let annotate = $state(true);
  let error = $state<string | null>(null);

  $effect(() => {
    const id = repo.id;
    api.log(id, logQuery({ path: `${id}/${path}`, follow: true, limit: 500 })).then(
      (h) => (history = h),
      () => (history = []),
    );
  });

  const filePath = $derived(history.find((c) => c.id === rev)?.historyPath ?? path);

  $effect(() => {
    const id = repo.id;
    const file = filePath;
    const at = rev;
    const annotated = annotate;
    let alive = true;
    error = null;
    const content = at ? api.fileAt(id, file, at) : api.worktreeFile(id, file);
    content.then(
      (t) => alive && (text = t ?? ""),
      (e) => alive && (error = errorMessage(e)),
    );
    blame = null;
    if (annotated) {
      api.blame(id, file, at).then(
        (b) => alive && (blame = b),
        (e) => alive && (error = errorMessage(e)),
      );
    }
    return () => {
      alive = false;
    };
  });

  const annotations = $derived(
    annotate && blame
      ? blame.map((b) => (/^0+$/.test(b.commit) ? "not committed" : `${shortId(b.commit).slice(0, 7)} ${new Date(b.timeMs ?? 0).toLocaleDateString()} ${b.author.slice(0, 14)}`))
      : undefined,
  );
</script>

<Modal title={`${filePath}${rev ? ` @ ${shortId(rev)}` : ""}`} {onClose} wide="full">
  <Split id="viewer.history" dir="row" initial={340} min={200} sizeSecond>
    {#snippet first()}
      <div class="pane viewer-main">
        <div class="row">
          <label class="check">
            <input type="checkbox" bind:checked={annotate} />
            Annotate
          </label>
          <button class="small" disabled={!rev} onclick={() => (rev = null)}>Working tree</button>
        </div>
        {#if error}<p class="error-text">{error}</p>{/if}
        <TextEditor
          value={text}
          {path}
          {annotations}
          onAnnotationClick={(line) => {
            const commit = blame?.[line]?.commit;
            if (commit && !/^0+$/.test(commit)) rev = commit;
          }}
        />
      </div>
    {/snippet}
    {#snippet second()}
      <aside class="viewer-history">
        <h3>History</h3>
        <ul class="list">
          {#each history as c (c.id)}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
            <li class="history-row{c.id === rev ? ' selected' : ''}" onclick={() => (rev = c.id)}>
              <span>{c.summary}</span>
              <span class="muted small-text">
                {c.shortId} · {c.author} · {formatTime(c.timeMs)}
              </span>
            </li>
          {/each}
        </ul>
      </aside>
    {/snippet}
  </Split>
</Modal>
