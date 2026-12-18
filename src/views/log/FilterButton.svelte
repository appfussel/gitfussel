<script lang="ts" module>
  /** `divider` draws a line after the option; `action` is a small button shown on hover that keeps the list open. */
  export type FilterOption = { value: string; label: string; group?: string; divider?: boolean; action?: { label: string; run: () => void } };
</script>

<script lang="ts">
  import Icon from "uifussel/components/Icon.svelte";
  import { ChevronDown, CloseIcon, SearchIcon } from "../../lib/icons";
  import { popupOpened } from "uifussel/lib/popup";

  /** `Label ▾`, or `Label: value ×` when set; opens a searchable list of options. */
  let {
    label,
    value,
    display,
    options,
    onChange,
    searchable = true,
    custom,
  }: {
    label: string;
    value: string | null;
    /** Shown instead of the value, e.g. a preset's label. */
    display?: string;
    options: FilterOption[];
    onChange: (value: string | null) => void;
    searchable?: boolean;
    /** Free text accepted from the search field (paths), with this hint. */
    custom?: string;
  } = $props();

  let open = $state(false);
  let search = $state("");
  let root: HTMLSpanElement;
  /** Fixed to the window, so a pane with hidden overflow does not cut it off. */
  let place = $state({ top: 0, left: 0 });

  const toggle = () => {
    if (!open) {
      const r = root.getBoundingClientRect();
      place = { top: r.bottom + 4, left: Math.max(4, Math.min(r.left, window.innerWidth - 324)) };
    }
    open = !open;
  };

  $effect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => root.contains(e.target as Node) || (open = false);
    const key = (e: KeyboardEvent) => e.key === "Escape" && (open = false);
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", key);
    const release = popupOpened(() => (open = false));
    return () => {
      release();
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", key);
    };
  });

  const pick = (v: string | null) => {
    onChange(v);
    open = false;
    search = "";
  };

  const needle = $derived(search.trim().toLowerCase());
  const shown = $derived(options.filter((o) => !needle || o.label.toLowerCase().includes(needle)));
  const groups = $derived.by(() => {
    const out: [string | undefined, FilterOption[]][] = [];
    for (const o of shown) {
      const last = out[out.length - 1];
      if (last && last[0] === o.group) last[1].push(o);
      else out.push([o.group, [o]]);
    }
    return out;
  });
</script>

<span class="filter" bind:this={root}>
  <button class="filter-button{value ? ' set' : ''}{open ? ' open' : ''}" onclick={toggle}>
    {#if value}
      {label}: <strong>{display ?? value}</strong>
    {:else}
      {label} <Icon of={ChevronDown} size={10} />
    {/if}
  </button>
  {#if value}
    <button class="filter-clear" title="Clear {label} filter" onclick={() => pick(null)}>
      <Icon of={CloseIcon} />
    </button>
  {/if}
  {#if open}
    <div class="popup menu filter-popup" style:top="{place.top}px" style:left="{place.left}px" style:max-height="{Math.min(window.innerHeight * 0.6, window.innerHeight - place.top - 8)}px">
      {#if searchable || custom}
        <label class="search popover-search">
          <Icon of={SearchIcon} />
          <!-- svelte-ignore a11y_autofocus -->
          <input
            autofocus
            placeholder={custom ?? `Search ${label.toLowerCase()}`}
            bind:value={search}
            onkeydown={(e) => {
              if (e.key !== "Enter") return;
              if (custom && search.trim()) pick(search.trim());
              else if (shown.length) pick(shown[0].value);
            }}
          />
        </label>
      {/if}
      <ul>
        {#if value}
          <li>
            <button onclick={() => pick(null)}>Clear filter</button>
          </li>
        {/if}
        {#each groups as [group, items], i (`${group ?? ""}${i}`)}
          <li>
            {#if group}<div class="menu-label">{group}</div>{/if}
            <ul>
              {#each items as o (o.value)}
                <li class:divided={o.divider} class:has-action={!!o.action}>
                  <button class={o.value === value ? "selected" : undefined} title={o.label} onclick={() => pick(o.value)}>
                    {o.label}
                  </button>
                  {#if o.action}
                    <button class="filter-action" onclick={() => o.action?.run()}>{o.action.label}</button>
                  {/if}
                </li>
              {/each}
            </ul>
          </li>
        {/each}
        {#if shown.length === 0 && !custom}<li class="muted filter-empty">Nothing found</li>{/if}
      </ul>
    </div>
  {/if}
</span>
