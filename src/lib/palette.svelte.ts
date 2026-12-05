import { onMount } from "svelte";
import type { IconType } from "./icons";
import { useRepo } from "./repo.svelte";
import type { Combo } from "./shortcuts.svelte";

/** One entry of the command palette. */
export type PaletteItem = {
  label: string;
  /** Shown on the right, e.g. "Repository" or "Branch". */
  group: string;
  run: () => void;
  icon?: IconType;
  keys?: Combo;
  /** Why it cannot run right now. */
  disabled?: string | false;
};

/** Entries a view adds while it is shown; asked again every time the palette opens. */
export type PaletteSource = () => PaletteItem[] | Promise<PaletteItem[]>;

class Palette {
  open = $state(false);
}

export const palette = new Palette();

/** Adds `source`'s entries to the palette while the calling component is mounted. */
export function usePalette(source: PaletteSource) {
  const repo = useRepo();
  onMount(() => {
    repo.paletteSources.add(source);
    return () => repo.paletteSources.delete(source);
  });
}
