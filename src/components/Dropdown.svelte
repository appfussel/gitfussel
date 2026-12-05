<script lang="ts" generics="T extends string">
  import { ChevronDown } from "../lib/icons";
  import Icon from "./Icon.svelte";

  /** A styled replacement for <select>; WebKitGTK draws native selects in the system theme. */
  let {
    value,
    options,
    onChange,
    onKeyDown,
    label,
    disabled = false,
  }: {
    value: T;
    options: readonly T[];
    onChange: (value: T) => void;
    onKeyDown?: (e: KeyboardEvent) => void;
    label?: string;
    disabled?: boolean;
  } = $props();

  let open = $state(false);
  let place = $state({ left: 0, minWidth: 0, bottom: 0 });
  let root = $state<HTMLDivElement>();
  const index = $derived(options.indexOf(value));

  $effect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => root?.contains(e.target as Node) || (open = false);
    window.addEventListener("mousedown", close);
    window.addEventListener("blur", () => (open = false), { once: true });
    return () => window.removeEventListener("mousedown", close);
  });

  // The list is fixed so scrolling parents do not clip it, and always opens upwards.
  const toggle = () => {
    if (!open && root) {
      const rect = root.getBoundingClientRect();
      place = {
        left: rect.left,
        minWidth: rect.width,
        bottom: window.innerHeight - rect.top + 3,
      };
    }
    open = !open;
  };

  const pick = (option: T) => {
    onChange(option);
    open = false;
  };

  const keyDown = (e: KeyboardEvent) => {
    onKeyDown?.(e);
    if (e.defaultPrevented) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const step = e.key === "ArrowDown" ? 1 : -1;
      onChange(options[Math.min(options.length - 1, Math.max(0, index + step))]);
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      toggle();
    } else if (e.key === "Escape" && open) {
      e.preventDefault();
      open = false;
    } else if (e.key.length === 1) {
      const match = options.find((o) => o.toLowerCase().startsWith(e.key.toLowerCase()));
      if (match) onChange(match);
    }
  };
</script>

<div class="dropdown" bind:this={root}>
  <button
    type="button"
    class="dropdown-button{open ? ' open' : ''}"
    aria-label={label}
    aria-haspopup="listbox"
    aria-expanded={open}
    {disabled}
    onclick={toggle}
    onkeydown={keyDown}
  >
    <span>{value}</span>
    <Icon of={ChevronDown} />
  </button>
  {#if open}
    <ul class="dropdown-list" role="listbox" style:left="{place.left}px" style:min-width="{place.minWidth}px" style:bottom="{place.bottom}px">
      {#each options as option (option)}
        <li>
          <button type="button" role="option" aria-selected={option === value} class={option === value ? "selected" : undefined} tabindex={-1} onclick={() => pick(option)}>
            {option}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>
